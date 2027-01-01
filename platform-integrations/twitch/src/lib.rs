//! Модуль Twitch. Лише офіційні API: Device Code Flow, Helix, EventSub WebSocket.

mod auth;
mod error;
mod events;
mod eventsub;
mod helix;
mod store;

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::Duration,
};

use sa_core::bus::EventBus;
use serde::Serialize;
use tokio::{runtime::Handle, sync::watch, task::JoinHandle, time::Instant};

pub use auth::{SCOPES, Tokens};
pub use error::{Error, Result};
pub use helix::{
    Account, AnnouncementColor, BlockedTerm, ChatMode, ChatSettings, Pinned, Session, Suspicion,
    UserInfo,
};
pub use store::{MemoryStore, TokenStore};

const VALIDATE_EVERY: Duration = Duration::from_secs(3600);
const MAX_PAUSE_SECONDS: u64 = 60;
/// Після такої тривалості з'єднання вважаємо стабільним і рахуємо спроби знову з нуля.
const STABLE_AFTER: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub auth: String,
    pub helix: String,
    pub eventsub: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            auth: "https://id.twitch.tv/oauth2".into(),
            helix: "https://api.twitch.tv/helix".into(),
            eventsub: "wss://eventsub.wss.twitch.tv/ws".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Status {
    SignedOut {
        error: Option<Error>,
    },
    /// Користувач має підтвердити вхід у браузері.
    AwaitingUser {
        code: String,
        url: String,
    },
    /// Вхід є, але користувач вимкнув платформу.
    Disabled,
    Connecting,
    Connected {
        account: Account,
        missing: Vec<&'static str>,
    },
    Reconnecting {
        account: Option<Account>,
        error: Error,
    },
}

struct Inner {
    http: reqwest::Client,
    endpoints: Endpoints,
    store: Arc<dyn TokenStore>,
    bus: EventBus,
    runtime: Handle,
    client_id: RwLock<String>,
    status: watch::Sender<Status>,
    session: RwLock<Option<Arc<Session>>>,
    task: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Clone)]
pub struct Twitch(Arc<Inner>);

impl Twitch {
    pub fn new(
        endpoints: Endpoints,
        client_id: String,
        store: Arc<dyn TokenStore>,
        bus: EventBus,
        runtime: Handle,
    ) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent(concat!("WhitehostTTS/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self(Arc::new(Inner {
            http,
            endpoints,
            store,
            bus,
            runtime,
            client_id: RwLock::new(client_id),
            status: watch::Sender::new(Status::SignedOut { error: None }),
            session: RwLock::new(None),
            task: Mutex::new(None),
        })))
    }

    pub fn status(&self) -> watch::Receiver<Status> {
        self.0.status.subscribe()
    }

    pub fn session(&self) -> Result<Arc<Session>> {
        let session = self.0.session.read().unwrap_or_else(PoisonError::into_inner);
        session.clone().ok_or(Error::SignedOut)
    }

    /// Підключається зі збереженим входом, якщо він є.
    pub fn connect(&self) {
        self.replace_task(|inner| async move {
            let tokens = match inner.store.load() {
                Ok(Some(tokens)) => tokens,
                Ok(None) => return inner.sign_out_with(None),
                Err(error) => return inner.sign_out_with(Some(error)),
            };
            inner.stay_connected(tokens).await;
        });
    }

    /// Зупиняє з'єднання, але не забуває вхід.
    pub fn disconnect(&self) {
        self.stop();
        let has_login = matches!(self.0.store.load(), Ok(Some(_)));
        self.0.status.send_replace(if has_login {
            Status::Disabled
        } else {
            Status::SignedOut { error: None }
        });
    }

    pub fn sign_in(&self) {
        self.replace_task(|inner| async move {
            match inner.authorize().await {
                Ok(tokens) => inner.stay_connected(tokens).await,
                Err(error) => inner.sign_out_with(Some(error)),
            }
        });
    }

    /// Забуває вхід на цьому комп'ютері та скасовує його у Twitch.
    pub async fn sign_out(&self) -> Result<()> {
        let session = self.session().ok();
        self.stop();
        self.0.store.clear()?;
        self.0.sign_out_with(None);
        if let Some(session) = session
            && let Err(error) = session.revoke().await
        {
            tracing::warn!(%error, "twitch token was not revoked");
        }
        Ok(())
    }

    /// Вхід прив'язаний до застосунку, тому зі зміною ID його треба повторити.
    pub fn set_client_id(&self, id: String) -> Result<()> {
        self.stop();
        self.0.store.clear()?;
        *self.0.client_id.write().unwrap_or_else(PoisonError::into_inner) = id;
        self.0.sign_out_with(None);
        Ok(())
    }

    fn task(&self) -> MutexGuard<'_, Option<JoinHandle<()>>> {
        self.0.task.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stop(&self) {
        if let Some(task) = self.task().take() {
            task.abort();
        }
        self.0.set_session(None);
    }

    fn replace_task<F: Future<Output = ()> + Send + 'static>(
        &self,
        work: impl FnOnce(Arc<Inner>) -> F,
    ) {
        self.stop();
        self.0.status.send_replace(Status::Connecting);
        *self.task() = Some(self.0.runtime.spawn(work(self.0.clone())));
    }
}

impl Inner {
    fn set_session(&self, session: Option<Arc<Session>>) {
        *self.session.write().unwrap_or_else(PoisonError::into_inner) = session;
    }

    fn sign_out_with(&self, error: Option<Error>) {
        self.set_session(None);
        self.status.send_replace(Status::SignedOut { error });
    }

    fn client_id(&self) -> Result<String> {
        let id = self.client_id.read().unwrap_or_else(PoisonError::into_inner).clone();
        if id.is_empty() { Err(Error::NoClientId) } else { Ok(id) }
    }

    async fn authorize(&self) -> Result<Tokens> {
        let client_id = self.client_id()?;
        let auth =
            auth::Auth { http: &self.http, endpoints: &self.endpoints, client_id: &client_id };
        let code = auth.device_code().await?;
        self.status.send_replace(Status::AwaitingUser {
            code: code.user_code.clone(),
            url: code.verification_uri.clone(),
        });
        let tokens = auth.wait_for_user(&code).await?;
        self.store.save(&tokens)?;
        self.status.send_replace(Status::Connecting);
        Ok(tokens)
    }

    /// Тримає з'єднання, доки задачу не зупинять або не знадобиться новий вхід.
    async fn stay_connected(&self, tokens: Tokens) {
        let mut session: Option<Arc<Session>> = None;
        let mut attempt = 0;
        loop {
            let started = Instant::now();
            let error = match self.connect_once(&mut session, &tokens).await {
                Ok(never) => match never {},
                Err(error) => error,
            };
            tracing::warn!(%error, "twitch connection ended");
            if error.needs_user() {
                if error == Error::AuthExpired
                    && let Err(error) = self.store.clear()
                {
                    tracing::error!(%error, "expired twitch login was not removed");
                }
                return self.sign_out_with(Some(error));
            }
            attempt = if started.elapsed() > STABLE_AFTER { 0 } else { attempt + 1 };
            let account = session.as_ref().map(|s| s.account.clone());
            self.status.send_replace(Status::Reconnecting { account, error });
            tokio::time::sleep(pause(attempt)).await;
        }
    }

    async fn connect_once(
        &self,
        slot: &mut Option<Arc<Session>>,
        tokens: &Tokens,
    ) -> Result<std::convert::Infallible> {
        let session = match slot {
            Some(session) => session.clone(),
            None => {
                let opened = Session::open(
                    self.http.clone(),
                    self.endpoints.clone(),
                    self.client_id()?,
                    self.store.clone(),
                    // Після збою під час запуску токен міг уже оновитися в сховищі.
                    self.store.load()?.unwrap_or_else(|| tokens.clone()),
                );
                let session = Arc::new(opened.await?);
                self.set_session(Some(session.clone()));
                slot.insert(session).clone()
            }
        };
        let connected = |missing| {
            let account = session.account.clone();
            self.status.send_replace(Status::Connected { account, missing });
        };
        tokio::select! {
            error = eventsub::run(&session, &self.bus, connected) => Err(error),
            error = keep_valid(&session) => Err(error),
        }
    }
}

/// Щогодинна перевірка токена. Завершується лише тоді, коли вхід уже не діє.
async fn keep_valid(session: &Session) -> Error {
    loop {
        tokio::time::sleep(VALIDATE_EVERY).await;
        match session.validate().await {
            Ok(_) => {}
            Err(error) if error.needs_user() => return error,
            Err(error) => tracing::warn!(%error, "twitch token check postponed"),
        }
    }
}

/// 1, 2, 4 … 60 секунд із випадковим зсувом, щоб не підключатися всім одночасно.
fn pause(attempt: u32) -> Duration {
    let base = (1u64 << attempt.min(6)).min(MAX_PAUSE_SECONDS) * 1000;
    let noise = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()));
    Duration::from_millis(base / 2 + noise % (base / 2 + 1))
}
