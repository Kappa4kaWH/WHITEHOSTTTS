//! Виклики Helix від імені власника каналу.

use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::{
    Endpoints, Error, Result, TokenStore, Tokens,
    auth::{Auth, message, parse},
};

/// Обмеження Twitch: 14 днів.
const MAX_TIMEOUT_SECONDS: u32 = 1_209_600;
const MAX_MESSAGE_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub login: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    #[serde(flatten)]
    pub account: Account,
    pub created_at: String,
    pub follows_since: Option<String>,
    pub is_moderator: bool,
    pub is_vip: bool,
    pub is_banned: bool,
    /// Порожньо для вічного блокування.
    pub banned_until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ChatSettings {
    pub emote_mode: bool,
    pub follower_mode: bool,
    pub follower_mode_duration: Option<u32>,
    pub slow_mode: bool,
    pub slow_mode_wait_time: Option<u32>,
    pub subscriber_mode: bool,
    pub unique_chat_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatMode {
    EmoteMode,
    FollowerMode,
    SlowMode,
    SubscriberMode,
    UniqueChatMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pinned {
    pub id: String,
    pub author: String,
    pub text: String,
    /// Порожньо, коли закріплено до кінця стріму.
    pub ends_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedTerm {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnouncementColor {
    Primary,
    Blue,
    Green,
    Orange,
    Purple,
}

/// Позначка підозрілого користувача.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(serialize = "SCREAMING_SNAKE_CASE", deserialize = "snake_case"))]
pub enum Suspicion {
    /// Модератори бачать позначку біля повідомлень.
    ActiveMonitoring,
    /// Повідомлення бачать лише модератори.
    Restricted,
}

pub struct Session {
    pub account: Account,
    pub(crate) client_id: String,
    pub(crate) http: Client,
    pub(crate) endpoints: Endpoints,
    store: Arc<dyn TokenStore>,
    tokens: Mutex<Tokens>,
}

impl Session {
    /// Перевіряє збережений вхід і за потреби оновлює токен.
    pub(crate) async fn open(
        http: Client,
        endpoints: Endpoints,
        client_id: String,
        store: Arc<dyn TokenStore>,
        tokens: Tokens,
    ) -> Result<Self> {
        let unknown = Account { id: String::new(), login: String::new(), name: String::new() };
        let mut session = Self {
            account: unknown,
            client_id,
            http,
            endpoints,
            store,
            tokens: Mutex::new(tokens),
        };
        let valid = session.validate().await?;
        let id = [("id", valid.user_id.as_str())];
        let users = session.call(Method::GET, "users", &id, None).await?;
        let name = users["data"][0]["display_name"].as_str().unwrap_or(&valid.login).to_owned();
        session.account = Account { id: valid.user_id, login: valid.login, name };
        Ok(session)
    }

    fn auth(&self) -> Auth<'_> {
        Auth { http: &self.http, endpoints: &self.endpoints, client_id: &self.client_id }
    }

    /// Twitch вимагає перевіряти токен під час запуску та щогодини.
    pub(crate) async fn validate(&self) -> Result<crate::auth::Validation> {
        let access = self.tokens.lock().await.access.clone();
        let valid = match self.auth().validate(&access).await? {
            Some(valid) => valid,
            None => {
                let access = self.refresh(&access).await?;
                self.auth().validate(&access).await?.ok_or(Error::AuthExpired)?
            }
        };
        match crate::auth::SCOPES.iter().find(|s| !valid.scopes.iter().any(|v| v == *s)) {
            Some(missing) => Err(Error::MissingScope((*missing).to_owned())),
            None => Ok(valid),
        }
    }

    pub(crate) async fn revoke(&self) -> Result<()> {
        let access = self.tokens.lock().await.access.clone();
        self.auth().revoke(&access).await
    }

    /// Оновлює токен один раз, навіть якщо кілька запитів отримали відмову одночасно.
    async fn refresh(&self, stale: &str) -> Result<String> {
        let mut tokens = self.tokens.lock().await;
        if tokens.access != stale {
            return Ok(tokens.access.clone());
        }
        let fresh = self.auth().refresh(&tokens.refresh).await?;
        *tokens = fresh;
        if let Err(error) = self.store.save(&tokens) {
            tracing::error!(%error, "refreshed twitch login was not saved");
        }
        Ok(tokens.access.clone())
    }

    pub(crate) async fn call(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value> {
        let mut access = self.tokens.lock().await.access.clone();
        let mut refreshed = false;
        loop {
            let mut request = self
                .http
                .request(method.clone(), format!("{}/{path}", self.endpoints.helix))
                .query(query)
                .header("Client-Id", &self.client_id)
                .bearer_auth(&access);
            if let Some(body) = &body {
                request = request.json(body);
            }
            let response = request.send().await?;
            let status = response.status();
            let bytes = response.bytes().await?;
            let answer: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            if status.is_success() {
                return Ok(answer);
            }
            let reason = message(&answer).to_owned();
            tracing::warn!(path, status = status.as_u16(), reason, "twitch refused request");
            return Err(match status {
                StatusCode::UNAUTHORIZED if reason.to_lowercase().contains("scope") => {
                    Error::MissingScope(reason)
                }
                StatusCode::UNAUTHORIZED if !refreshed => {
                    access = self.refresh(&access).await?;
                    refreshed = true;
                    continue;
                }
                StatusCode::UNAUTHORIZED => Error::AuthExpired,
                StatusCode::TOO_MANY_REQUESTS => Error::RateLimited,
                s if s.is_server_error() => Error::Unavailable(s.to_string()),
                s if reason.is_empty() => Error::Rejected(s.to_string()),
                _ => Error::Rejected(reason),
            });
        }
    }

    pub(crate) async fn subscribe(
        &self,
        session_id: &str,
        kind: &str,
        version: &str,
        condition: Value,
    ) -> Result<()> {
        let body = json!({
            "type": kind, "version": version, "condition": condition,
            "transport": { "method": "websocket", "session_id": session_id },
        });
        self.call(Method::POST, "eventsub/subscriptions", &[], Some(body)).await.map(drop)
    }

    pub async fn send_message(&self, text: &str, reply_to: Option<&str>) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Rejected("повідомлення порожнє".into()));
        }
        if text.chars().count() > MAX_MESSAGE_CHARS {
            return Err(Error::Rejected(format!("більше ніж {MAX_MESSAGE_CHARS} символів")));
        }
        let mut body = json!({
            "broadcaster_id": self.account.id, "sender_id": self.account.id, "message": text,
        });
        if let Some(parent) = reply_to {
            body["reply_parent_message_id"] = parent.into();
        }
        let answer = self.call(Method::POST, "chat/messages", &[], Some(body)).await?;
        // Twitch відповідає 200, навіть коли повідомлення затримав AutoMod.
        let sent = &answer["data"][0];
        if sent["is_sent"].as_bool() == Some(true) {
            return Ok(());
        }
        let reason = sent["drop_reason"]["message"].as_str().unwrap_or("повідомлення не надіслано");
        Err(Error::Rejected(reason.to_owned()))
    }

    fn moderation(&self) -> [(&str, &str); 2] {
        [("broadcaster_id", &self.account.id), ("moderator_id", &self.account.id)]
    }

    pub async fn delete_message(&self, message_id: &str) -> Result<()> {
        let [a, b] = self.moderation();
        let query = [a, b, ("message_id", message_id)];
        self.call(Method::DELETE, "moderation/chat", &query, None).await.map(drop)
    }

    pub async fn clear_chat(&self) -> Result<()> {
        self.call(Method::DELETE, "moderation/chat", &self.moderation(), None).await.map(drop)
    }

    /// Користувач не зможе писати, доки не підтвердить, що прочитав попередження.
    pub async fn warn(&self, user_id: &str, reason: &str) -> Result<()> {
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(Error::Rejected("потрібна причина попередження".into()));
        }
        let body = json!({ "data": { "user_id": user_id, "reason": shorten(reason) } });
        let query = self.moderation();
        self.call(Method::POST, "moderation/warnings", &query, Some(body)).await.map(drop)
    }

    /// `None` знімає позначку.
    pub async fn set_suspicion(&self, user_id: &str, status: Option<Suspicion>) -> Result<()> {
        let [a, b] = self.moderation();
        let path = "moderation/suspicious_users";
        match status {
            Some(status) => {
                let body = json!({ "user_id": user_id, "status": status });
                self.call(Method::POST, path, &[a, b], Some(body)).await.map(drop)
            }
            None => {
                let query = [a, b, ("user_id", user_id)];
                self.call(Method::DELETE, path, &query, None).await.map(drop)
            }
        }
    }

    pub async fn set_vip(&self, user_id: &str, vip: bool) -> Result<()> {
        let method = if vip { Method::POST } else { Method::DELETE };
        let query = [("broadcaster_id", self.account.id.as_str()), ("user_id", user_id)];
        self.call(method, "channels/vips", &query, None).await.map(drop)
    }

    pub async fn pinned(&self) -> Result<Option<Pinned>> {
        let answer = self.call(Method::GET, "chat/pins", &self.moderation(), None).await?;
        let pin = &answer["data"][0];
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        Ok(pin["message_id"].as_str().map(|id| Pinned {
            id: id.to_owned(),
            author: text(&pin["sender_user_name"]),
            text: text(&pin["message"]["text"]),
            ends_at: pin["ends_at"].as_str().filter(|s| !s.is_empty()).map(str::to_owned),
        }))
    }

    /// Без `seconds` закріплює до кінця стріму. Попереднє закріплене повідомлення замінюється.
    pub async fn pin(&self, message_id: &str, seconds: Option<u32>) -> Result<()> {
        let [a, b] = self.moderation();
        let duration = seconds.map(|s| s.clamp(30, 1800).to_string());
        let mut query = vec![a, b, ("message_id", message_id)];
        if let Some(duration) = &duration {
            query.push(("duration_seconds", duration));
        }
        self.call(Method::PUT, "chat/pins", &query, None).await.map(drop)
    }

    pub async fn unpin(&self, message_id: &str) -> Result<()> {
        let [a, b] = self.moderation();
        let query = [a, b, ("message_id", message_id)];
        self.call(Method::DELETE, "chat/pins", &query, None).await.map(drop)
    }

    pub async fn announce(&self, text: &str, color: AnnouncementColor) -> Result<()> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > MAX_MESSAGE_CHARS {
            return Err(Error::Rejected(format!("потрібно від 1 до {MAX_MESSAGE_CHARS} символів")));
        }
        let body = json!({ "message": text, "color": color });
        let query = self.moderation();
        self.call(Method::POST, "chat/announcements", &query, Some(body)).await.map(drop)
    }

    pub async fn shoutout(&self, user_id: &str) -> Result<()> {
        let id = self.account.id.as_str();
        let query =
            [("from_broadcaster_id", id), ("to_broadcaster_id", user_id), ("moderator_id", id)];
        self.call(Method::POST, "chat/shoutouts", &query, None).await.map(drop)
    }

    pub async fn resolve_held(&self, message_id: &str, allow: bool) -> Result<()> {
        let action = if allow { "ALLOW" } else { "DENY" };
        let body = json!({ "user_id": self.account.id, "msg_id": message_id, "action": action });
        self.call(Method::POST, "moderation/automod/message", &[], Some(body)).await.map(drop)
    }

    pub async fn shield_mode(&self) -> Result<bool> {
        let path = "moderation/shield_mode";
        let answer = self.call(Method::GET, path, &self.moderation(), None).await?;
        Ok(answer["data"][0]["is_active"].as_bool().unwrap_or_default())
    }

    pub async fn set_shield_mode(&self, active: bool) -> Result<()> {
        let body = json!({ "is_active": active });
        let query = self.moderation();
        self.call(Method::PUT, "moderation/shield_mode", &query, Some(body)).await.map(drop)
    }

    pub async fn blocked_terms(&self) -> Result<Vec<BlockedTerm>> {
        let [a, b] = self.moderation();
        let mut terms = vec![];
        let mut after = String::new();
        loop {
            let mut query = vec![a, b, ("first", "100")];
            if !after.is_empty() {
                query.push(("after", &after));
            }
            let mut answer =
                self.call(Method::GET, "moderation/blocked_terms", &query, None).await?;
            terms.extend(parse::<Vec<BlockedTerm>>(answer["data"].take())?);
            let next = answer["pagination"]["cursor"].as_str().unwrap_or_default().to_owned();
            if next.is_empty() || next == after {
                return Ok(terms);
            }
            after = next;
        }
    }

    pub async fn add_blocked_term(&self, text: &str) -> Result<()> {
        let body = json!({ "text": text.trim() });
        let query = self.moderation();
        self.call(Method::POST, "moderation/blocked_terms", &query, Some(body)).await.map(drop)
    }

    pub async fn remove_blocked_term(&self, id: &str) -> Result<()> {
        let [a, b] = self.moderation();
        let query = [a, b, ("id", id)];
        self.call(Method::DELETE, "moderation/blocked_terms", &query, None).await.map(drop)
    }

    /// Без `seconds` блокує назавжди.
    pub async fn ban(
        &self,
        user_id: &str,
        seconds: Option<u32>,
        reason: Option<&str>,
    ) -> Result<()> {
        let mut data = json!({ "user_id": user_id });
        if let Some(reason) = reason.map(str::trim).filter(|r| !r.is_empty()) {
            data["reason"] = shorten(reason).into();
        }
        if let Some(seconds) = seconds {
            data["duration"] = seconds.clamp(1, MAX_TIMEOUT_SECONDS).into();
        }
        let body = Some(json!({ "data": data }));
        self.call(Method::POST, "moderation/bans", &self.moderation(), body).await.map(drop)
    }

    /// Знімає і блокування, і тайм-аут.
    pub async fn unban(&self, user_id: &str) -> Result<()> {
        let [a, b] = self.moderation();
        let query = [a, b, ("user_id", user_id)];
        self.call(Method::DELETE, "moderation/bans", &query, None).await.map(drop)
    }

    pub async fn set_moderator(&self, user_id: &str, moderator: bool) -> Result<()> {
        let method = if moderator { Method::POST } else { Method::DELETE };
        let query = [("broadcaster_id", self.account.id.as_str()), ("user_id", user_id)];
        self.call(method, "moderation/moderators", &query, None).await.map(drop)
    }

    pub async fn chat_settings(&self) -> Result<ChatSettings> {
        let answer = self.call(Method::GET, "chat/settings", &self.moderation(), None).await?;
        first(answer)
    }

    /// `value`: секунди для повільного режиму, хвилини для режиму фоловерів.
    pub async fn set_chat_mode(
        &self,
        mode: ChatMode,
        enabled: bool,
        value: Option<u32>,
    ) -> Result<ChatSettings> {
        let (key, value_key) = match mode {
            ChatMode::EmoteMode => ("emote_mode", None),
            ChatMode::SubscriberMode => ("subscriber_mode", None),
            ChatMode::UniqueChatMode => ("unique_chat_mode", None),
            ChatMode::SlowMode => ("slow_mode", Some("slow_mode_wait_time")),
            ChatMode::FollowerMode => ("follower_mode", Some("follower_mode_duration")),
        };
        let mut body = json!({ key: enabled });
        if let (true, Some(name), Some(value)) = (enabled, value_key, value) {
            body[name] = value.into();
        }
        let query = self.moderation();
        first(self.call(Method::PATCH, "chat/settings", &query, Some(body)).await?)
    }

    pub async fn user_info(&self, login: &str) -> Result<UserInfo> {
        let login = login.trim().trim_start_matches('@').to_lowercase();
        if login.is_empty() || !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(Error::UserNotFound);
        }
        let users = self.call(Method::GET, "users", &[("login", &login)], None).await?;
        let user = &users["data"][0];
        let text = |key: &str| user[key].as_str().unwrap_or_default().to_owned();
        let id = text("id");
        if id.is_empty() {
            return Err(Error::UserNotFound);
        }
        let query = [("broadcaster_id", self.account.id.as_str()), ("user_id", id.as_str())];
        let (follow, moderator, ban, vip) = tokio::try_join!(
            self.call(Method::GET, "channels/followers", &query, None),
            self.call(Method::GET, "moderation/moderators", &query, None),
            self.call(Method::GET, "moderation/banned", &query, None),
            self.call(Method::GET, "channels/vips", &query, None),
        )?;
        let ban = &ban["data"][0];
        Ok(UserInfo {
            account: Account { id, login: text("login"), name: text("display_name") },
            created_at: text("created_at"),
            follows_since: follow["data"][0]["followed_at"].as_str().map(str::to_owned),
            is_moderator: !moderator["data"][0].is_null(),
            is_vip: !vip["data"][0].is_null(),
            is_banned: !ban.is_null(),
            banned_until: ban["expires_at"].as_str().filter(|s| !s.is_empty()).map(str::to_owned),
        })
    }
}

/// Twitch приймає причину до 500 символів.
fn shorten(reason: &str) -> String {
    reason.chars().take(MAX_MESSAGE_CHARS).collect()
}

fn first<T: serde::de::DeserializeOwned>(mut answer: Value) -> Result<T> {
    parse(answer["data"][0].take())
}
