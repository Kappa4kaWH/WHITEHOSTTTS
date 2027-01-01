//! Модуль YouTube Live. Лише офіційні API: вхід Google і YouTube Data API v3.

mod auth;
mod error;
mod events;
mod json_stream;
mod session;
mod store;

use std::{
    convert::Infallible,
    sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock},
    time::Duration,
};

use sa_core::bus::EventBus;
use serde::Serialize;
use tokio::{runtime::Handle, sync::watch, task::JoinHandle, time::Instant};

pub use auth::{Client, Login, SCOPE};
pub use error::{Error, Result};
pub use session::{Account, Session};
pub use store::{LoginStore, MemoryStore};

/// Пошук трансляції коштує 1 одиницю ліміту.
const SEARCH_EVERY: Duration = Duration::from_secs(120);
const SLOW_PAUSE: Duration = Duration::from_secs(600);
const MAX_PAUSE_SECONDS: u64 = 60;
const STABLE_AFTER: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub consent: String,
    pub auth: String,
    pub api: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            consent: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            auth: "https://oauth2.googleapis.com".into(),
            api: "https://youtube.googleapis.com/youtube/v3".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    SignedOut {
        error: Option<Error>,
    },
    /// Користувач має підтвердити вхід у браузері.
    AwaitingUser {
        url: String,
    },
    /// Вхід є, але користувач вимкнув платформу.
    Disabled,
    Connecting,
    /// Вхід є, активної трансляції немає.
    Waiting {
        account: Account,
    },
    Connected {
        account: Account,
        title: String,
    },
    Reconnecting {
        account: Option<Account>,
        error: Error,
    },
}

struct Inner {
    http: reqwest::Client,
    endpoints: Endpoints,
    store: Arc<dyn LoginStore>,
    bus: EventBus,
    runtime: Handle,
    status: watch::Sender<Status>,
    session: RwLock<Option<Arc<Session>>>,
    task: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Clone)]
pub struct Youtube(Arc<Inner>);

impl Youtube {
    pub fn new(
        endpoints: Endpoints,
        store: Arc<dyn LoginStore>,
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

    /// Підключається зі збереженим входом, якщо він є. Повторний виклик шукає трансляцію одразу.
    pub fn connect(&self) {
        // Сесію зберігаємо, щоб не втратити місце в чаті.
        let session = self.session().ok();
        self.replace_task(|inner| async move {
            match inner.store.load() {
                Ok(Some(login)) => inner.stay_connected(login, session).await,
                Ok(None) => inner.sign_out_with(None),
                Err(error) => inner.sign_out_with(Some(error)),
            }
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

    pub fn sign_in(&self, client: Client) {
        self.replace_task(|inner| async move {
            match inner.authorize(client).await {
                Ok(login) => inner.stay_connected(login, None).await,
                Err(error) => inner.sign_out_with(Some(error)),
            }
        });
    }

    /// Забуває вхід на цьому комп'ютері та скасовує його в Google.
    pub async fn sign_out(&self) -> Result<()> {
        let session = self.session().ok();
        self.stop();
        self.0.store.clear()?;
        self.0.sign_out_with(None);
        if let Some(session) = session
            && let Err(error) = session.revoke().await
        {
            tracing::warn!(%error, "google token was not revoked");
        }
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

    async fn authorize(&self, client: Client) -> Result<Login> {
        let attempt = auth::Attempt::start(&self.endpoints, &client).await?;
        self.status.send_replace(Status::AwaitingUser { url: attempt.url.clone() });
        let login = attempt.finish(&self.http, &self.endpoints, client).await?;
        self.store.save(&login)?;
        self.status.send_replace(Status::Connecting);
        Ok(login)
    }

    /// Тримає з'єднання, доки задачу не зупинять або не знадобиться новий вхід.
    async fn stay_connected(&self, login: Login, mut session: Option<Arc<Session>>) {
        let mut attempt = 0;
        loop {
            let started = Instant::now();
            let error = match self.follow(&mut session, &login).await {
                Ok(never) => match never {},
                Err(error) => error,
            };
            tracing::warn!(%error, "youtube connection ended");
            if error.needs_user() {
                if let Err(error) = self.store.clear() {
                    tracing::error!(%error, "expired youtube login was not removed");
                }
                return self.sign_out_with(Some(error));
            }
            attempt = if started.elapsed() > STABLE_AFTER { 0 } else { attempt + 1 };
            let pause = if error.is_slow() { SLOW_PAUSE } else { pause(attempt) };
            let account = session.as_ref().map(|s| s.account.clone());
            self.status.send_replace(Status::Reconnecting { account, error });
            tokio::time::sleep(pause).await;
        }
    }

    /// Чекає на трансляцію та читає її чат.
    async fn follow(&self, slot: &mut Option<Arc<Session>>, login: &Login) -> Result<Infallible> {
        let session = match slot {
            Some(session) => session.clone(),
            None => {
                let login = self.store.load()?.unwrap_or_else(|| login.clone());
                let opened = Session::open(
                    self.http.clone(),
                    self.endpoints.clone(),
                    self.store.clone(),
                    login,
                );
                slot.insert(Arc::new(opened.await?)).clone()
            }
        };
        self.set_session(Some(session.clone()));
        loop {
            if let Some(broadcast) = session.find_broadcast().await? {
                let account = session.account.clone();
                self.status.send_replace(Status::Connected { account, title: broadcast.title });
                session.read_chat(&broadcast.chat_id, &self.bus).await?;
            }
            self.status.send_replace(Status::Waiting { account: session.account.clone() });
            tokio::time::sleep(SEARCH_EVERY).await;
        }
    }
}

/// 1, 2, 4 … 60 секунд.
fn pause(attempt: u32) -> Duration {
    Duration::from_secs((1u64 << attempt.min(6)).min(MAX_PAUSE_SECONDS))
}
