//! Виклики YouTube Data API від імені власника каналу.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex as SyncMutex, PoisonError},
    time::Duration,
};

use reqwest::{Client as Http, Method, Response, StatusCode};
use sa_core::bus::EventBus;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::{sync::Mutex, time::Instant};

use crate::{
    Endpoints, Error, LoginStore, Result,
    auth::{self, Login},
    events::convert,
    json_stream::JsonStream,
};

const MAX_MESSAGE_CHARS: usize = 200;
/// Обмеження YouTube: 24 години.
const MAX_TIMEOUT_SECONDS: u32 = 86_400;
/// Сервер сам закриває потік приблизно через 10 секунд.
const STREAM_LIMIT: Duration = Duration::from_secs(60);
/// Кожне підключення коштує 5 одиниць денного ліміту, тому не частішаємо,
/// а в тихому чаті робимо паузи довшими.
const MIN_CYCLE: Duration = Duration::from_secs(5);
const QUIET_STEP: Duration = Duration::from_secs(2);
const MAX_QUIET_STEPS: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Broadcast {
    pub chat_id: String,
    pub title: String,
}

pub struct Session {
    pub account: Account,
    http: Http,
    endpoints: Endpoints,
    store: Arc<dyn LoginStore>,
    login: Mutex<Login>,
    /// Чат активної трансляції.
    chat: SyncMutex<Option<String>>,
    /// Де зупинилося читання: ID чату та позначка сторінки.
    position: SyncMutex<Option<(String, String)>>,
    /// Зняти блокування можна лише за його ID, а списку блокувань API не має.
    bans: SyncMutex<HashMap<String, String>>,
}

fn lock<T>(mutex: &SyncMutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    pub(crate) async fn open(
        http: Http,
        endpoints: Endpoints,
        store: Arc<dyn LoginStore>,
        login: Login,
    ) -> Result<Self> {
        let mut session = Self {
            account: Account { id: String::new(), name: String::new() },
            http,
            endpoints,
            store,
            login: Mutex::new(login),
            chat: SyncMutex::default(),
            position: SyncMutex::default(),
            bans: SyncMutex::default(),
        };
        let query = [("part", "snippet"), ("mine", "true")];
        let channels = session.call(Method::GET, "channels", &query, None).await?;
        let channel = &channels["items"][0];
        let id = channel["id"]
            .as_str()
            .ok_or_else(|| Error::Rejected("в акаунті Google немає каналу YouTube".into()))?;
        let name = channel["snippet"]["title"].as_str().unwrap_or(id).to_owned();
        session.account = Account { id: id.to_owned(), name };
        Ok(session)
    }

    pub(crate) async fn revoke(&self) -> Result<()> {
        let login = self.login.lock().await.clone();
        auth::revoke(&self.http, &self.endpoints, &login).await
    }

    /// Дійсний токен. `rejected`: токен, який YouTube щойно не прийняв.
    async fn access(&self, rejected: Option<&str>) -> Result<String> {
        let mut login = self.login.lock().await;
        if login.is_stale() || rejected == Some(login.access.as_str()) {
            *login = auth::refresh(&self.http, &self.endpoints, &login).await?;
            if let Err(error) = self.store.save(&login) {
                tracing::error!(%error, "refreshed youtube login was not saved");
            }
        }
        Ok(login.access.clone())
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
        limit: Option<Duration>,
    ) -> Result<Response> {
        let mut access = self.access(None).await?;
        let mut refreshed = false;
        loop {
            let mut request = self
                .http
                .request(method.clone(), format!("{}/{path}", self.endpoints.api))
                .query(query)
                .bearer_auth(&access);
            if let Some(body) = body {
                request = request.json(body);
            } else if method == Method::POST {
                request = request.header("Content-Length", 0);
            }
            if let Some(limit) = limit {
                request = request.timeout(limit);
            }
            let response = request.send().await?;
            let status = response.status();
            if status.is_success() {
                return Ok(response);
            }
            if status == StatusCode::UNAUTHORIZED && !refreshed {
                access = self.access(Some(&access)).await?;
                refreshed = true;
                continue;
            }
            let bytes = response.bytes().await?;
            return Err(refusal(path, status, &bytes));
        }
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value> {
        let response = self.request(method, path, query, body.as_ref(), None).await?;
        let bytes = response.bytes().await?;
        Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Активна трансляція з чатом, якщо вона є.
    pub(crate) async fn find_broadcast(&self) -> Result<Option<Broadcast>> {
        let query = [("part", "snippet"), ("broadcastStatus", "active"), ("broadcastType", "all")];
        let answer = self.call(Method::GET, "liveBroadcasts", &query, None).await?;
        let found = answer["items"].as_array().into_iter().flatten().find_map(|item| {
            let snippet = &item["snippet"];
            Some(Broadcast {
                chat_id: snippet["liveChatId"].as_str()?.to_owned(),
                title: snippet["title"].as_str().unwrap_or_default().to_owned(),
            })
        });
        *lock(&self.chat) = found.as_ref().map(|b| b.chat_id.clone());
        Ok(found)
    }

    /// Читає чат, доки він не завершиться.
    pub(crate) async fn read_chat(&self, chat_id: &str, bus: &EventBus) -> Result<()> {
        let mut quiet = 0;
        loop {
            let started = Instant::now();
            match self.read_stream(chat_id, bus).await {
                Ok(0) => quiet = (quiet + 1).min(MAX_QUIET_STEPS),
                Ok(_) => quiet = 0,
                Err(Error::ChatEnded) => {
                    *lock(&self.chat) = None;
                    return Ok(());
                }
                Err(error) => {
                    // Застарілу позначку сторінки YouTube не приймає. Почнемо читати заново.
                    if matches!(error, Error::Rejected(_)) {
                        *lock(&self.position) = None;
                    }
                    return Err(error);
                }
            }
            let pause = MIN_CYCLE.saturating_sub(started.elapsed()).max(QUIET_STEP * quiet);
            tokio::time::sleep(pause).await;
        }
    }

    /// Одне підключення до потоку. Повертає кількість отриманих записів.
    async fn read_stream(&self, chat_id: &str, bus: &EventBus) -> Result<usize> {
        let resumed = lock(&self.position).clone().filter(|(chat, _)| chat == chat_id);
        // Перша відповідь без позначки містить те, що було в чаті до підключення.
        let mut history = resumed.is_none();
        let mut query = vec![("part", "id,snippet,authorDetails"), ("liveChatId", chat_id)];
        if let Some((_, page)) = &resumed {
            query.push(("pageToken", page));
        }
        let path = "liveChat/messages/stream";
        let mut response =
            self.request(Method::GET, path, &query, None, Some(STREAM_LIMIT)).await?;
        let mut stream = JsonStream::default();
        let mut received = 0;
        while let Some(chunk) = response.chunk().await? {
            for page in stream.push(&chunk)? {
                if page["error"].is_object() {
                    return Err(refusal(path, StatusCode::OK, page.to_string().as_bytes()));
                }
                for item in page["items"].as_array().into_iter().flatten() {
                    received += 1;
                    convert(item, history).into_iter().for_each(|event| bus.publish(event));
                }
                history = false;
                if let Some(next) = page["nextPageToken"].as_str() {
                    *lock(&self.position) = Some((chat_id.to_owned(), next.to_owned()));
                }
                if page["offlineAt"].is_string() {
                    return Err(Error::ChatEnded);
                }
            }
        }
        Ok(received)
    }

    fn chat_id(&self) -> Result<String> {
        lock(&self.chat).clone().ok_or(Error::NotLive)
    }

    pub async fn send_message(&self, text: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Rejected("повідомлення порожнє".into()));
        }
        if text.chars().count() > MAX_MESSAGE_CHARS {
            return Err(Error::Rejected(format!("більше ніж {MAX_MESSAGE_CHARS} символів")));
        }
        let body = json!({ "snippet": {
            "liveChatId": self.chat_id()?, "type": "textMessageEvent",
            "textMessageDetails": { "messageText": text },
        }});
        self.insert("liveChat/messages", body).await.map(drop)
    }

    pub async fn delete_message(&self, id: &str) -> Result<()> {
        self.call(Method::DELETE, "liveChat/messages", &[("id", id)], None).await.map(drop)
    }

    /// Без `seconds` блокує назавжди.
    pub async fn ban(&self, channel: &str, seconds: Option<u32>) -> Result<()> {
        let mut snippet = json!({
            "liveChatId": self.chat_id()?, "type": "permanent",
            "bannedUserDetails": { "channelId": channel },
        });
        if let Some(seconds) = seconds {
            snippet["type"] = "temporary".into();
            snippet["banDurationSeconds"] =
                seconds.clamp(1, MAX_TIMEOUT_SECONDS).to_string().into();
        }
        let ban = self.insert("liveChat/bans", json!({ "snippet": snippet })).await?;
        if let Some(id) = ban["id"].as_str() {
            lock(&self.bans).insert(channel.to_owned(), id.to_owned());
        }
        Ok(())
    }

    pub async fn unban(&self, channel: &str) -> Result<()> {
        let id = lock(&self.bans).get(channel).cloned().ok_or(Error::UnknownBan)?;
        self.call(Method::DELETE, "liveChat/bans", &[("id", &id)], None).await?;
        lock(&self.bans).remove(channel);
        Ok(())
    }

    pub async fn set_moderator(&self, channel: &str, moderator: bool) -> Result<()> {
        let chat = self.chat_id()?;
        if moderator {
            let body = json!({ "snippet": {
                "liveChatId": chat, "moderatorDetails": { "channelId": channel },
            }});
            return self.insert("liveChat/moderators", body).await.map(drop);
        }
        let mut page = String::new();
        loop {
            let mut query =
                vec![("part", "id,snippet"), ("liveChatId", &chat), ("maxResults", "50")];
            if !page.is_empty() {
                query.push(("pageToken", &page));
            }
            let list = self.call(Method::GET, "liveChat/moderators", &query, None).await?;
            let found = list["items"].as_array().into_iter().flatten().find_map(|item| {
                (item["snippet"]["moderatorDetails"]["channelId"] == channel)
                    .then(|| item["id"].as_str())?
            });
            if let Some(id) = found {
                return self
                    .call(Method::DELETE, "liveChat/moderators", &[("id", id)], None)
                    .await
                    .map(drop);
            }
            match list["nextPageToken"].as_str() {
                Some(next) => page = next.to_owned(),
                None => return Err(Error::Rejected("цей глядач не модератор".into())),
            }
        }
    }

    async fn insert(&self, path: &str, body: Value) -> Result<Value> {
        self.call(Method::POST, path, &[("part", "snippet")], Some(body)).await
    }
}

fn refusal(path: &str, status: StatusCode, body: &[u8]) -> Error {
    let body: Value = serde_json::from_slice(body).unwrap_or_default();
    // Потоковий метод загортає помилку в масив.
    let error = if body.is_array() { &body[0]["error"] } else { &body["error"] };
    let reason = error["errors"][0]["reason"].as_str().unwrap_or_default();
    let detail = error["details"][0]["reason"].as_str().unwrap_or_default();
    let message = error["message"].as_str().unwrap_or_default();
    tracing::warn!(path, status = status.as_u16(), reason, detail, "youtube refused request");
    match reason {
        "quotaExceeded" | "dailyLimitExceeded" => Error::Quota,
        "rateLimitExceeded" | "userRateLimitExceeded" => Error::RateLimited,
        "accessNotConfigured" => Error::ApiDisabled,
        "liveChatEnded" | "liveChatNotFound" => Error::ChatEnded,
        "liveChatDisabled" => Error::ChatDisabled,
        "liveStreamingNotEnabled" => Error::LiveNotEnabled,
        _ if detail == "SERVICE_DISABLED" => Error::ApiDisabled,
        _ if status == StatusCode::UNAUTHORIZED => Error::AuthExpired,
        _ if status == StatusCode::TOO_MANY_REQUESTS => Error::RateLimited,
        _ if status.is_server_error() => Error::Unavailable(status.to_string()),
        _ if message.is_empty() => Error::Rejected(status.to_string()),
        _ => Error::Rejected(message.to_owned()),
    }
}
