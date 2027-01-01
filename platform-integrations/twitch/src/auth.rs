//! Вхід через Device Code Flow. Програма публічна, тому секрету в ній немає.

use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Endpoints, Error, Result};

/// Підписки, рейди й Bits приходять через чат, тому окремих дозволів для них не просимо.
pub const SCOPES: &[&str] = &[
    "user:read:chat",
    "user:write:chat",
    "moderator:read:followers",
    "moderator:manage:chat_messages",
    "moderator:manage:banned_users",
    "moderator:manage:chat_settings",
    "channel:manage:moderators",
    "channel:manage:vips",
    "moderator:manage:announcements",
    "moderator:manage:automod",
    "moderator:manage:blocked_terms",
    "moderator:manage:shield_mode",
    "moderator:manage:shoutouts",
    "moderator:manage:suspicious_users",
    "moderator:manage:warnings",
];

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    #[serde(rename = "access_token")]
    pub access: String,
    #[serde(rename = "refresh_token")]
    pub refresh: String,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tokens(***)")
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Validation {
    pub user_id: String,
    pub login: String,
    #[serde(default)]
    pub scopes: Vec<String>,
}

pub(crate) struct Auth<'a> {
    pub http: &'a Client,
    pub endpoints: &'a Endpoints,
    pub client_id: &'a str,
}

impl Auth<'_> {
    pub async fn device_code(&self) -> Result<DeviceCode> {
        let form = [("client_id", self.client_id), ("scopes", &SCOPES.join(" "))];
        match self.post("device", &form).await? {
            (status, body) if status.is_success() => parse(body),
            (StatusCode::BAD_REQUEST | StatusCode::FORBIDDEN, _) => Err(Error::BadClientId),
            (status, _) => Err(Error::Unavailable(status.to_string())),
        }
    }

    /// Чекає, доки користувач підтвердить вхід у браузері.
    pub async fn wait_for_user(&self, code: &DeviceCode) -> Result<Tokens> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(code.expires_in);
        let mut pause = Duration::from_secs(code.interval.max(1));
        let scopes = SCOPES.join(" ");
        let form = [
            ("client_id", self.client_id),
            ("scopes", &scopes),
            ("device_code", &code.device_code),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ];
        while tokio::time::Instant::now() + pause < deadline {
            tokio::time::sleep(pause).await;
            let (status, body) = match self.post("token", &form).await {
                Ok(response) => response,
                // Короткий збій мережі не скасовує вхід.
                Err(Error::Network(_)) => continue,
                Err(error) => return Err(error),
            };
            if status.is_success() {
                return parse(body);
            }
            match message(&body).to_lowercase().as_str() {
                "authorization_pending" => {}
                "slow_down" => pause += Duration::from_secs(5),
                _ if status.is_server_error() => {}
                "invalid device code" => return Err(Error::CodeExpired),
                other => return Err(Error::Rejected(other.to_owned())),
            }
        }
        Err(Error::CodeExpired)
    }

    /// Токен оновлення одноразовий: відповідь треба зберегти перед використанням.
    pub async fn refresh(&self, refresh: &str) -> Result<Tokens> {
        let form = [
            ("client_id", self.client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ];
        match self.post("token", &form).await? {
            (status, body) if status.is_success() => parse(body),
            (StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN, _) => {
                Err(Error::AuthExpired)
            }
            (status, _) => Err(Error::Unavailable(status.to_string())),
        }
    }

    /// `None`, якщо токен доступу вже не діє.
    pub async fn validate(&self, access: &str) -> Result<Option<Validation>> {
        let response = self
            .http
            .get(format!("{}/validate", self.endpoints.auth))
            .header("Authorization", format!("OAuth {access}"))
            .send()
            .await?;
        match response.status() {
            StatusCode::UNAUTHORIZED => Ok(None),
            status if status.is_success() => Ok(Some(response.json().await?)),
            status => Err(Error::Unavailable(status.to_string())),
        }
    }

    pub async fn revoke(&self, access: &str) -> Result<()> {
        self.post("revoke", &[("client_id", self.client_id), ("token", access)]).await.map(drop)
    }

    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<(StatusCode, Value)> {
        let url = format!("{}/{path}", self.endpoints.auth);
        let response = self.http.post(url).form(form).send().await?;
        let status = response.status();
        let body = response.bytes().await?;
        Ok((status, serde_json::from_slice(&body).unwrap_or(Value::Null)))
    }
}

pub(crate) fn message(body: &Value) -> &str {
    body["message"].as_str().unwrap_or_default()
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(body: Value) -> Result<T> {
    serde_json::from_value(body).map_err(|e| Error::Protocol(e.to_string()))
}
