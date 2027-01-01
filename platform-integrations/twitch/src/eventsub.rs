//! З'єднання EventSub WebSocket: привітання, підписки, контроль тиші, перепідключення.

use std::{
    collections::{HashSet, VecDeque},
    pin::Pin,
    time::Duration,
};

use futures_util::{SinkExt, StreamExt, future::join_all};
use sa_core::bus::EventBus;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

use crate::{Error, Result, events, helix::Session};

const KEEPALIVE_SECONDS: u64 = 30;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REMEMBERED_IDS: usize = 512;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Deserialize)]
struct Envelope {
    metadata: Metadata,
    #[serde(default)]
    payload: Value,
}

#[derive(Deserialize)]
struct Metadata {
    message_id: String,
    message_type: String,
    subscription_type: Option<String>,
}

/// Twitch може надіслати те саме сповіщення двічі.
#[derive(Default)]
struct Seen {
    ids: HashSet<String>,
    order: VecDeque<String>,
}

impl Seen {
    fn is_new(&mut self, id: &str) -> bool {
        if !self.ids.insert(id.to_owned()) {
            return false;
        }
        self.order.push_back(id.to_owned());
        if self.order.len() > REMEMBERED_IDS
            && let Some(old) = self.order.pop_front()
        {
            self.ids.remove(&old);
        }
        true
    }
}

struct Connection {
    socket: Socket,
    session_id: String,
    /// Найдовша дозволена тиша.
    silence: Duration,
}

impl Connection {
    async fn open(url: &str) -> Result<Self> {
        timeout(CONNECT_TIMEOUT, Self::handshake(url))
            .await
            .map_err(|_| Error::Network("websocket handshake timeout".into()))?
    }

    async fn handshake(url: &str) -> Result<Self> {
        let (mut socket, _) = connect_async(url).await.map_err(network)?;
        loop {
            let envelope = receive(&mut socket).await?;
            if envelope.metadata.message_type != "session_welcome" {
                continue;
            }
            let session = &envelope.payload["session"];
            let id = session["id"].as_str().ok_or(Error::Protocol("no session id".into()))?;
            let keepalive = session["keepalive_timeout_seconds"].as_u64();
            return Ok(Self {
                session_id: id.to_owned(),
                silence: Duration::from_secs(keepalive.unwrap_or(KEEPALIVE_SECONDS) + 5),
                socket,
            });
        }
    }

    async fn next(&mut self) -> Result<Envelope> {
        timeout(self.silence, receive(&mut self.socket))
            .await
            .map_err(|_| Error::Network("keepalive timeout".into()))?
    }
}

async fn receive(socket: &mut Socket) -> Result<Envelope> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => return Ok(serde_json::from_str(&text)?),
            // Відповідь pong бібліотека готує сама, її треба лише відправити.
            Some(Ok(Message::Ping(_))) => socket.flush().await.map_err(network)?,
            Some(Ok(Message::Close(frame))) => {
                let code = frame.map_or(0, |f| f.code.into());
                return Err(Error::Network(format!("closed by twitch, code {code}")));
            }
            Some(Ok(_)) => {}
            Some(Err(error)) => return Err(network(error)),
            None => return Err(Error::Network("connection ended".into())),
        }
    }
}

fn network(error: impl std::fmt::Display) -> Error {
    Error::Network(error.to_string())
}

/// Підписується на все. Без чату працювати немає сенсу, решта може бути недоступна.
async fn subscribe(session: &Session, session_id: &str) -> Result<Vec<&'static str>> {
    let id = &session.account.id;
    let chat = json!({ "broadcaster_user_id": id, "user_id": id });
    let follow = json!({ "broadcaster_user_id": id, "moderator_user_id": id });
    let list = [
        ("channel.chat.message", "1", &chat),
        ("channel.chat.notification", "1", &chat),
        ("channel.chat.message_delete", "1", &chat),
        ("channel.chat.clear_user_messages", "1", &chat),
        ("channel.chat.clear", "1", &chat),
        ("channel.follow", "2", &follow),
        ("automod.message.hold", "2", &follow),
        ("automod.message.update", "2", &follow),
    ];
    let results = join_all(list.iter().map(|(kind, version, condition)| {
        session.subscribe(session_id, kind, version, (*condition).clone())
    }))
    .await;
    let mut missing = vec![];
    for ((kind, ..), result) in list.iter().zip(results) {
        match result {
            Ok(()) => {}
            Err(error) if *kind == "channel.chat.message" || error.needs_user() => {
                return Err(error);
            }
            Err(error) => {
                tracing::warn!(kind, %error, "subscription failed");
                missing.push(*kind);
            }
        }
    }
    Ok(missing)
}

/// Працює, доки є з'єднання. Завжди завершується помилкою з причиною.
pub(crate) async fn run(
    session: &Session,
    bus: &EventBus,
    on_connected: impl Fn(Vec<&'static str>),
) -> Error {
    match serve(session, bus, on_connected).await {
        Ok(never) => match never {},
        Err(error) => error,
    }
}

async fn serve(
    session: &Session,
    bus: &EventBus,
    on_connected: impl Fn(Vec<&'static str>),
) -> Result<std::convert::Infallible> {
    let url =
        format!("{}?keepalive_timeout_seconds={KEEPALIVE_SECONDS}", session.endpoints.eventsub);
    let mut connection = Connection::open(&url).await?;
    on_connected(subscribe(session, &connection.session_id).await?);

    let mut seen = Seen::default();
    // Під час планового переїзду старе з'єднання читаємо, доки нове не привітається.
    let mut moving: Option<Pin<Box<dyn Future<Output = Result<Connection>> + Send>>> = None;
    loop {
        let envelope = tokio::select! {
            moved = async { match moving.as_mut() {
                Some(future) => future.await,
                None => std::future::pending().await,
            }} => {
                let mut old = std::mem::replace(&mut connection, moved?);
                moving = None;
                let _ = old.socket.close(None).await;
                tracing::info!("moved to a new twitch connection");
                continue;
            }
            envelope = connection.next() => envelope?,
        };
        let Envelope { metadata, mut payload } = envelope;
        if !seen.is_new(&metadata.message_id) {
            continue;
        }
        match metadata.message_type.as_str() {
            "notification" => {
                let kind = metadata.subscription_type.unwrap_or_default();
                match events::convert(&kind, payload["event"].take()) {
                    Ok(events) => events.into_iter().for_each(|event| bus.publish(event)),
                    Err(error) => tracing::error!(kind, %error, "twitch event skipped"),
                }
            }
            "session_reconnect" => {
                let url = payload["session"]["reconnect_url"]
                    .as_str()
                    .ok_or(Error::Protocol("no reconnect url".into()))?
                    .to_owned();
                moving = Some(Box::pin(async move { Connection::open(&url).await }));
            }
            "revocation" => {
                let status = payload["subscription"]["status"].as_str().unwrap_or_default();
                tracing::warn!(status, "twitch subscription revoked");
                if status == "authorization_revoked" || status == "user_removed" {
                    return Err(Error::AuthExpired);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_are_dropped_and_memory_is_bounded() {
        let mut seen = Seen::default();
        assert!(seen.is_new("a"));
        assert!(!seen.is_new("a"));
        for i in 0..2000 {
            seen.is_new(&i.to_string());
        }
        assert_eq!((seen.ids.len(), seen.order.len()), (REMEMBERED_IDS, REMEMBERED_IDS));
    }
}
