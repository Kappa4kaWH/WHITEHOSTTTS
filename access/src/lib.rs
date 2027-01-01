//! Доступ за інвайт-кодом: активація та періодична перевірка на сервері.

mod error;

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::sync::watch;

pub use error::{Error, Result};

/// Скільки програма працює без зв'язку із сервером після останньої вдалої перевірки.
const OFFLINE_GRACE: Duration = Duration::from_secs(3 * 24 * 3600);
const CHECK_INTERVAL: Duration = Duration::from_secs(30 * 60);
const RETRY_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub token: String,
    /// Секунди Unix, коли сервер востаннє підтвердив доступ.
    pub confirmed_at: u64,
}

pub trait GrantStore: Send + Sync {
    fn load(&self) -> Result<Option<Grant>>;
    fn save(&self, grant: &Grant) -> Result<()>;
    fn clear(&self) -> Result<()>;
}

/// Лише в пам'яті: для тестів і систем без захищеного сховища.
#[derive(Default)]
pub struct MemoryStore(pub Mutex<Option<Grant>>);

impl GrantStore for MemoryStore {
    fn load(&self) -> Result<Option<Grant>> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }
    fn save(&self, grant: &Grant) -> Result<()> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(grant.clone());
        Ok(())
    }
    fn clear(&self) -> Result<()> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Checking,
    Open,
    /// Потрібен код.
    Locked {
        error: Option<Error>,
    },
    /// Код активовано, але перевірити його зараз неможливо.
    Unverified {
        error: Error,
    },
}

struct Server {
    url: String,
    http: reqwest::Client,
}

pub struct Access {
    /// `None`: збірка без сервера кодів, доступ вільний.
    server: Option<Server>,
    store: Arc<dyn GrantStore>,
    status: watch::Sender<Status>,
    /// Активація та перевірка не повинні перетинатися.
    turn: tokio::sync::Mutex<()>,
}

#[derive(Deserialize)]
struct Activated {
    token: String,
}

#[derive(Deserialize)]
struct Checked {
    active: bool,
}

/// Ключі застосунку Google, які власник зберігає на сервері.
#[derive(Deserialize)]
pub struct GoogleClient {
    pub id: String,
    pub secret: String,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
}

impl Access {
    pub fn new(url: Option<&str>, store: Arc<dyn GrantStore>) -> Result<Self> {
        let server = match url {
            Some(url) => Some(Server {
                url: url.trim_end_matches('/').to_owned(),
                http: reqwest::Client::builder()
                    .timeout(Duration::from_secs(15))
                    .user_agent(concat!("WhitehostTTS/", env!("CARGO_PKG_VERSION")))
                    .build()?,
            }),
            None => None,
        };
        let status = if server.is_some() { Status::Checking } else { Status::Open };
        Ok(Self { server, store, status: watch::Sender::new(status), turn: Default::default() })
    }

    pub fn status(&self) -> watch::Receiver<Status> {
        self.status.subscribe()
    }

    pub fn is_open(&self) -> bool {
        *self.status.borrow() == Status::Open
    }

    pub async fn activate(&self, code: &str) -> Result<()> {
        let Some(server) = &self.server else { return Ok(()) };
        let _turn = self.turn.lock().await;
        let Activated { token } =
            server.post("/v1/activate", &serde_json::json!({ "code": code })).await?;
        self.store.save(&Grant { token, confirmed_at: now() })?;
        self.set(Status::Open);
        Ok(())
    }

    pub async fn google_client(&self) -> Result<GoogleClient> {
        let (Some(server), Some(grant)) = (&self.server, self.store.load()?) else {
            return Err(Error::NoGoogle);
        };
        server.post("/v1/google", &serde_json::json!({ "token": grant.token })).await
    }

    pub async fn check(&self) {
        let Some(server) = &self.server else { return };
        let _turn = self.turn.lock().await;
        let status = self.verify(server).await;
        self.set(status);
    }

    /// Перевіряє доступ, доки працює програма.
    pub async fn watch(&self) {
        if self.server.is_none() {
            return;
        }
        loop {
            self.check().await;
            let pause = if self.is_open() { CHECK_INTERVAL } else { RETRY_INTERVAL };
            tokio::time::sleep(pause).await;
        }
    }

    async fn verify(&self, server: &Server) -> Status {
        let grant = match self.store.load() {
            Ok(Some(grant)) => grant,
            // Повідомлення про скасування має лишатися на екрані.
            Ok(None) => match &*self.status.borrow() {
                locked @ Status::Locked { .. } => return locked.clone(),
                _ => return Status::Locked { error: None },
            },
            Err(error) => return Status::Unverified { error },
        };
        let body = serde_json::json!({ "token": grant.token });
        match server.post::<Checked>("/v1/check", &body).await {
            Ok(Checked { active: true }) => {
                let confirmed = Grant { confirmed_at: now(), ..grant };
                if let Err(error) = self.store.save(&confirmed) {
                    tracing::warn!(%error, "access confirmation was not saved");
                }
                Status::Open
            }
            Ok(Checked { active: false }) => {
                tracing::info!("access was revoked");
                if let Err(error) = self.store.clear() {
                    tracing::warn!(%error, "revoked access was not removed");
                }
                Status::Locked { error: Some(Error::Revoked) }
            }
            Err(error) => {
                tracing::warn!(%error, "access was not verified");
                // Час із майбутнього означає переведений годинник.
                let fresh = now()
                    .checked_sub(grant.confirmed_at)
                    .is_some_and(|age| age < OFFLINE_GRACE.as_secs());
                if fresh { Status::Open } else { Status::Unverified { error } }
            }
        }
    }

    fn set(&self, status: Status) {
        self.status.send_if_modified(|current| {
            let changed = *current != status;
            *current = status;
            changed
        });
    }
}

impl Server {
    async fn post<T: DeserializeOwned>(&self, path: &str, body: &serde_json::Value) -> Result<T> {
        let response = self.http.post(format!("{}{path}", self.url)).json(body).send().await?;
        let status = response.status();
        if status.is_success() {
            return Ok(response.json().await?);
        }
        // Лише відомі відмови стосуються коду, решта означає збій сервера чи мережі.
        let refusal = response.json::<Refusal>().await.map(|r| r.error).unwrap_or_default();
        Err(match refusal.as_str() {
            "unknown" | "bad_request" => Error::Unknown,
            "used" => Error::Used,
            "expired" => Error::Expired,
            "revoked" => Error::Revoked,
            "not_configured" => Error::NoGoogle,
            _ => Error::Unavailable(status.to_string()),
        })
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
