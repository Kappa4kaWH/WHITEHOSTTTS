//! Вхід через Google у браузері: PKCE і відповідь на локальну адресу 127.0.0.1.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client as Http, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use url::Url;

use crate::{Endpoints, Error, Result};

/// Читання чату, повідомлення та модерація. Інших дозволів програма не просить.
pub const SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";

const SIGN_IN_LIMIT: Duration = Duration::from_secs(600);
/// Браузер може відкрити з'єднання про запас і нічого не надіслати.
const READ_LIMIT: Duration = Duration::from_secs(2);
const MAX_REQUEST: usize = 8192;
const EXPIRY_MARGIN: u64 = 60;

/// Ключі застосунку Google. Їх видає сервер власника, у програмі їх немає.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Login {
    pub client: Client,
    pub access: String,
    pub refresh: String,
    /// Секунди Unix.
    pub expires_at: u64,
}

impl Login {
    pub(crate) fn is_stale(&self) -> bool {
        self.expires_at <= now() + EXPIRY_MARGIN
    }
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
}

pub(crate) struct Attempt {
    listener: TcpListener,
    redirect: String,
    verifier: String,
    state: String,
    pub url: String,
}

impl Attempt {
    pub async fn start(endpoints: &Endpoints, client: &Client) -> Result<Self> {
        let io = |e: std::io::Error| Error::Network(e.to_string());
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(io)?;
        let redirect = format!("http://127.0.0.1:{}", listener.local_addr().map_err(io)?.port());
        let (verifier, state) = (random()?, random()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let url = Url::parse_with_params(
            &endpoints.consent,
            [
                ("client_id", client.id.as_str()),
                ("redirect_uri", &redirect),
                ("response_type", "code"),
                ("scope", SCOPE),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("state", &state),
                ("access_type", "offline"),
                // Без повторної згоди Google не видає токен оновлення вдруге.
                ("prompt", "consent select_account"),
            ],
        )
        .map_err(|e| Error::Protocol(e.to_string()))?;
        Ok(Self { listener, redirect, verifier, state, url: url.into() })
    }

    /// Чекає, доки браузер повернеться з кодом, і обмінює його на токени.
    pub async fn finish(self, http: &Http, endpoints: &Endpoints, client: Client) -> Result<Login> {
        let code = tokio::time::timeout(SIGN_IN_LIMIT, self.code())
            .await
            .map_err(|_| Error::TimedOut)??;
        let answer = exchange(
            http,
            endpoints,
            &[
                ("client_id", &client.id),
                ("client_secret", &client.secret),
                ("code", &code),
                ("code_verifier", &self.verifier),
                ("grant_type", "authorization_code"),
                ("redirect_uri", &self.redirect),
            ],
        )
        .await?;
        if !answer.scope.split(' ').any(|s| s == SCOPE) {
            return Err(Error::Declined);
        }
        let refresh = answer
            .refresh_token
            .ok_or_else(|| Error::Protocol("refresh token is missing".into()))?;
        let expires_at = now() + answer.expires_in;
        Ok(Login { client, access: answer.access_token, refresh, expires_at })
    }

    async fn code(&self) -> Result<String> {
        loop {
            let (mut stream, _) =
                self.listener.accept().await.map_err(|e| Error::Network(e.to_string()))?;
            let Ok(Some(url)) = tokio::time::timeout(READ_LIMIT, requested(&mut stream)).await
            else {
                continue;
            };
            let param = |name: &str| {
                url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned())
            };
            // Запит без нашого state надіслав не Google.
            if url.path() != "/" || param("state").as_deref() != Some(&self.state) {
                answer(&mut stream, "404 Not Found", "Сторінку не знайдено.").await;
                continue;
            }
            let Some(code) = param("code") else {
                answer(&mut stream, "200 OK", "Доступ не надано. Поверніться до WHITEHOST TTS.")
                    .await;
                return Err(Error::Declined);
            };
            answer(&mut stream, "200 OK", "Готово. Цю вкладку можна закрити.").await;
            return Ok(code);
        }
    }
}

async fn requested(stream: &mut TcpStream) -> Option<Url> {
    let mut data = Vec::new();
    let mut buffer = [0; 1024];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 || data.len() > MAX_REQUEST {
            return None;
        }
        data.extend_from_slice(&buffer[..read]);
    }
    let head = String::from_utf8(data).ok()?;
    let target = head.strip_prefix("GET ")?.split(' ').next()?;
    Url::parse("http://127.0.0.1").ok()?.join(target).ok()
}

async fn answer(stream: &mut TcpStream, status: &str, text: &str) {
    let page = format!(
        "<!doctype html><html lang=uk><meta charset=utf-8><title>WHITEHOST TTS</title>\
         <body style=\"background:#0e1116;color:#e9edf2;font:18px system-ui;padding:3rem\">{text}"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    if let Err(error) = stream.write_all(response.as_bytes()).await {
        tracing::warn!(%error, "sign-in page was not delivered");
    }
    let _ = stream.shutdown().await;
}

pub(crate) async fn refresh(http: &Http, endpoints: &Endpoints, login: &Login) -> Result<Login> {
    let form = [
        ("client_id", login.client.id.as_str()),
        ("client_secret", &login.client.secret),
        ("grant_type", "refresh_token"),
        ("refresh_token", &login.refresh),
    ];
    let answer = exchange(http, endpoints, &form).await?;
    Ok(Login {
        client: login.client.clone(),
        access: answer.access_token,
        refresh: answer.refresh_token.unwrap_or_else(|| login.refresh.clone()),
        expires_at: now() + answer.expires_in,
    })
}

pub(crate) async fn revoke(http: &Http, endpoints: &Endpoints, login: &Login) -> Result<()> {
    let url = format!("{}/revoke", endpoints.auth);
    http.post(url).form(&[("token", &login.refresh)]).send().await?;
    Ok(())
}

async fn exchange(
    http: &Http,
    endpoints: &Endpoints,
    form: &[(&str, &str)],
) -> Result<TokenAnswer> {
    let response = http.post(format!("{}/token", endpoints.auth)).form(form).send().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(response.json().await?);
    }
    let body: Value = response.json().await.unwrap_or_default();
    let reason = body["error"].as_str().unwrap_or_default();
    tracing::warn!(status = status.as_u16(), reason, "google refused token request");
    Err(match (status, reason) {
        (_, "invalid_grant") => Error::AuthExpired,
        (_, "invalid_client" | "unauthorized_client" | "deleted_client") => Error::BadClient,
        (StatusCode::BAD_REQUEST, _) => {
            Error::Rejected(body["error_description"].as_str().unwrap_or(reason).to_owned())
        }
        _ => Error::Unavailable(status.to_string()),
    })
}

fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| Error::Protocol(e.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
