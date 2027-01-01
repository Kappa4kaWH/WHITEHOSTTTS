#![allow(clippy::unwrap_used)]

//! Повний шлях на імітаторі Twitch: вхід, чат, збої, модерація.

use std::{sync::Arc, time::Duration};

use futures_util::SinkExt;
use sa_core::bus::{AppEvent, EventBus, Subscription};
use sa_twitch::{
    AnnouncementColor, ChatMode, Endpoints, Error, MemoryStore, SCOPES, Status, Suspicion,
    TokenStore, Tokens, Twitch,
};
use serde_json::{Value, json};
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::Handle,
    time::timeout,
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, body_string_contains, header, method, path, query_param},
};

type Server = WebSocketStream<TcpStream>;

struct Rig {
    http: MockServer,
    ws: TcpListener,
    store: Arc<MemoryStore>,
    twitch: Twitch,
    events: Subscription,
}

fn tokens(name: &str) -> Tokens {
    Tokens { access: format!("access-{name}"), refresh: format!("refresh-{name}") }
}

async fn rig(stored: Option<Tokens>) -> Rig {
    let http = MockServer::start().await;
    let ws = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoints = Endpoints {
        auth: format!("{}/oauth2", http.uri()),
        helix: format!("{}/helix", http.uri()),
        eventsub: format!("ws://{}/ws", ws.local_addr().unwrap()),
    };
    let store = Arc::new(stored.map_or_else(MemoryStore::default, MemoryStore::with));
    let bus = EventBus::default();
    let events = bus.subscribe();
    let twitch =
        Twitch::new(endpoints, "client".into(), store.clone(), bus, Handle::current()).unwrap();
    Rig { http, ws, store, twitch, events }
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

impl Rig {
    async fn mount(&self, mock: wiremock::MockBuilder, response: ResponseTemplate) {
        mock.respond_with(response).mount(&self.http).await;
    }

    async fn accept_token(&self, access: &str) {
        let valid = json!({ "user_id": "7", "login": "kappa", "scopes": SCOPES });
        let auth = format!("OAuth {access}");
        let check =
            Mock::given(path("/oauth2/validate")).and(header("Authorization", auth.as_str()));
        self.mount(check, ok(valid)).await;
        let bearer = format!("Bearer {access}");
        let user = json!({ "data": [{ "id": "7", "login": "kappa", "display_name": "Каппа" }] });
        let users = Mock::given(path("/helix/users")).and(header("Authorization", bearer.as_str()));
        self.mount(users, ok(user)).await;
        let subscribe = Mock::given(path("/helix/eventsub/subscriptions"))
            .and(header("Authorization", bearer.as_str()));
        self.mount(subscribe, ResponseTemplate::new(202).set_body_json(json!({}))).await;
    }

    async fn refuse_other_tokens(&self) {
        let refused =
            ResponseTemplate::new(401).set_body_json(json!({ "message": "invalid access token" }));
        self.mount(Mock::given(path("/oauth2/validate")), refused).await;
    }

    async fn client(&self) -> Server {
        let (stream, _) = timeout(Duration::from_secs(5), self.ws.accept()).await.unwrap().unwrap();
        accept_async(stream).await.unwrap()
    }

    async fn connected(&self) -> Server {
        let mut server = self.client().await;
        welcome(&mut server, "s1").await;
        self.until(|s| matches!(s, Status::Connected { .. })).await;
        server
    }

    async fn until(&self, check: impl FnMut(&Status) -> bool) -> Status {
        let mut status = self.twitch.status();
        timeout(Duration::from_secs(8), status.wait_for(check)).await.unwrap().unwrap().clone()
    }

    async fn next_text(&mut self) -> String {
        match timeout(Duration::from_secs(5), self.events.next()).await.unwrap() {
            Some(AppEvent::Chat(m)) => m.text.clone(),
            other => panic!("unexpected {other:?}"),
        }
    }
}

async fn push(server: &mut Server, kind: &str, id: &str, payload: Value) {
    let frame = json!({ "metadata": { "message_id": id, "message_type": kind,
        "message_timestamp": "2027-01-01T00:00:00Z", "subscription_type": "channel.chat.message" }, "payload": payload });
    server.send(Message::text(frame.to_string())).await.unwrap();
}

async fn welcome(server: &mut Server, id: &str) {
    let session = json!({ "session": { "id": id, "status": "connected", "keepalive_timeout_seconds": 30, "reconnect_url": null } });
    push(server, "session_welcome", id, session).await;
}

async fn say(server: &mut Server, id: &str, text: &str) {
    let event = json!({ "event": {
        "chatter_user_id": "1", "chatter_user_login": "olena", "chatter_user_name": "Олена", "message_id": id,
        "message": { "text": text }, "badges": [], "cheer": null, "reply": null } });
    push(server, "notification", id, event).await;
}

#[tokio::test]
async fn first_sign_in_reaches_chat() {
    let mut rig = rig(None).await;
    rig.accept_token("access-new").await;
    let code = json!({ "device_code": "dev", "user_code": "ABCD", "expires_in": 1800, "interval": 1,
        "verification_uri": "https://www.twitch.tv/activate?device-code=ABCD" });
    rig.mount(
        Mock::given(path("/oauth2/device")).and(body_string_contains("client_id=client")),
        ok(code),
    )
    .await;
    Mock::given(path("/oauth2/token"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({ "message": "authorization_pending" })),
        )
        .up_to_n_times(1)
        .mount(&rig.http)
        .await;
    rig.mount(
        Mock::given(path("/oauth2/token")).and(body_string_contains("device_code=dev")),
        ok(json!({ "access_token": "access-new", "refresh_token": "refresh-new" })),
    )
    .await;

    rig.twitch.sign_in();
    let waiting = rig.until(|s| matches!(s, Status::AwaitingUser { .. })).await;
    assert!(matches!(waiting, Status::AwaitingUser { code, .. } if code == "ABCD"));
    let mut server = rig.connected().await;
    assert_eq!(rig.store.load().unwrap(), Some(tokens("new")));
    say(&mut server, "m1", "Привіт").await;
    assert_eq!(rig.next_text().await, "Привіт");
}

#[tokio::test]
async fn expired_token_is_refreshed_and_saved() {
    let rig = rig(Some(tokens("old"))).await;
    rig.accept_token("access-new").await;
    rig.refuse_other_tokens().await;
    rig.mount(
        Mock::given(path("/oauth2/token")).and(body_string_contains("refresh_token=refresh-old")),
        ok(json!({ "access_token": "access-new", "refresh_token": "refresh-new" })),
    )
    .await;
    rig.twitch.connect();
    rig.connected().await;
    assert_eq!(rig.store.load().unwrap(), Some(tokens("new")));
}

#[tokio::test]
async fn revoked_login_asks_to_sign_in_again() {
    let rig = rig(Some(tokens("old"))).await;
    rig.refuse_other_tokens().await;
    rig.mount(
        Mock::given(path("/oauth2/token")),
        ResponseTemplate::new(400).set_body_json(json!({ "message": "Invalid refresh token" })),
    )
    .await;
    rig.twitch.connect();
    let status = rig.until(|s| matches!(s, Status::SignedOut { .. })).await;
    assert_eq!(status, Status::SignedOut { error: Some(Error::AuthExpired) });
    assert_eq!(rig.store.load().unwrap(), None);
}

#[tokio::test]
async fn dropped_connection_recovers_by_itself() {
    let mut rig = rig(Some(tokens("a"))).await;
    rig.accept_token("access-a").await;
    rig.twitch.connect();
    drop(rig.connected().await);
    rig.until(|s| matches!(s, Status::Reconnecting { .. })).await;
    let mut server = rig.connected().await;
    say(&mut server, "m2", "Я знову тут").await;
    assert_eq!(rig.next_text().await, "Я знову тут");
}

#[tokio::test]
async fn planned_move_loses_and_repeats_nothing() {
    let mut rig = rig(Some(tokens("a"))).await;
    rig.accept_token("access-a").await;
    rig.twitch.connect();
    let mut old = rig.connected().await;
    let url = format!("ws://{}/moved", rig.ws.local_addr().unwrap());
    push(
        &mut old,
        "session_reconnect",
        "r",
        json!({ "session": { "id": "s1", "reconnect_url": url } }),
    )
    .await;
    let mut new = rig.client().await;
    say(&mut old, "m1", "зі старого").await;
    assert_eq!(rig.next_text().await, "зі старого");
    welcome(&mut new, "s2").await;
    say(&mut new, "m1", "зі старого").await;
    say(&mut new, "m2", "з нового").await;
    assert_eq!(rig.next_text().await, "з нового");
}

#[tokio::test]
async fn sign_out_forgets_and_revokes() {
    let rig = rig(Some(tokens("a"))).await;
    rig.accept_token("access-a").await;
    Mock::given(path("/oauth2/revoke"))
        .and(body_string_contains("token=access-a"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&rig.http)
        .await;
    rig.twitch.connect();
    let _server = rig.connected().await;
    rig.twitch.sign_out().await.unwrap();
    assert_eq!(rig.store.load().unwrap(), None);
    assert_eq!(rig.twitch.session().err(), Some(Error::SignedOut));
}

#[tokio::test]
async fn moderation_calls_match_helix() {
    let rig = rig(Some(tokens("a"))).await;
    rig.accept_token("access-a").await;
    rig.twitch.connect();
    let _server = rig.connected().await;
    let call = |verb: &str, at: &str| {
        Mock::given(method(verb))
            .and(path(format!("/helix/{at}")))
            .and(query_param("broadcaster_id", "7"))
    };
    let done = || ResponseTemplate::new(204);
    let strict = |mock: wiremock::MockBuilder, response| {
        mock.respond_with(response).expect(1).mount(&rig.http)
    };
    strict(call("DELETE", "moderation/chat").and(query_param("message_id", "m1")), done()).await;
    strict(
        call("POST", "moderation/bans").and(body_partial_json(
            json!({ "data": { "user_id": "1", "duration": 600, "reason": "спам" } }),
        )),
        ok(json!({})),
    )
    .await;
    strict(call("DELETE", "moderation/bans").and(query_param("user_id", "1")), done()).await;
    strict(call("POST", "moderation/moderators").and(query_param("user_id", "1")), done()).await;
    strict(call("DELETE", "moderation/moderators").and(query_param("user_id", "1")), done()).await;
    let settings = json!({ "data": [{ "emote_mode": false, "follower_mode": false, "follower_mode_duration": null,
        "slow_mode": true, "slow_mode_wait_time": 10, "subscriber_mode": false, "unique_chat_mode": false }] });
    strict(
        call("PATCH", "chat/settings")
            .and(body_partial_json(json!({ "slow_mode": true, "slow_mode_wait_time": 10 }))),
        ok(settings),
    )
    .await;

    for (verb, at, key, value) in [
        ("PUT", "chat/pins", "duration_seconds", "300"),
        ("DELETE", "chat/pins", "message_id", "m1"),
        ("POST", "channels/vips", "user_id", "1"),
        ("DELETE", "channels/vips", "user_id", "1"),
        ("DELETE", "moderation/suspicious_users", "user_id", "1"),
        ("DELETE", "moderation/blocked_terms", "id", "t1"),
    ] {
        strict(call(verb, at).and(query_param(key, value)), done()).await;
    }
    for (verb, at, body) in [
        ("POST", "moderation/warnings", json!({ "data": { "user_id": "1", "reason": "правила" } })),
        ("POST", "moderation/suspicious_users", json!({ "user_id": "1", "status": "RESTRICTED" })),
        ("POST", "chat/announcements", json!({ "message": "Увага", "color": "green" })),
        ("PUT", "moderation/shield_mode", json!({ "is_active": true })),
        ("POST", "moderation/blocked_terms", json!({ "text": "спам" })),
    ] {
        strict(call(verb, at).and(body_partial_json(body)), done()).await;
    }
    strict(
        Mock::given(path("/helix/moderation/automod/message"))
            .and(body_partial_json(json!({ "user_id": "7", "msg_id": "h1", "action": "DENY" }))),
        done(),
    )
    .await;
    strict(
        Mock::given(path("/helix/chat/shoutouts"))
            .and(query_param("from_broadcaster_id", "7"))
            .and(query_param("to_broadcaster_id", "1")),
        done(),
    )
    .await;
    let pin = json!({ "data": [{ "message_id": "m1", "sender_user_name": "Оля", "ends_at": null,
        "message": { "text": "Правила" } }] });
    strict(call("GET", "chat/pins"), ok(pin)).await;

    let session = rig.twitch.session().unwrap();
    session.pin("m1", Some(300)).await.unwrap();
    let pinned = session.pinned().await.unwrap().unwrap();
    assert_eq!((pinned.text.as_str(), pinned.ends_at), ("Правила", None));
    session.unpin("m1").await.unwrap();
    session.set_vip("1", true).await.unwrap();
    session.set_vip("1", false).await.unwrap();
    session.warn("1", "правила").await.unwrap();
    assert!(session.warn("1", " ").await.is_err());
    session.set_suspicion("1", Some(Suspicion::Restricted)).await.unwrap();
    session.set_suspicion("1", None).await.unwrap();
    session.announce("Увага", AnnouncementColor::Green).await.unwrap();
    session.shoutout("1").await.unwrap();
    session.resolve_held("h1", false).await.unwrap();
    session.set_shield_mode(true).await.unwrap();
    session.add_blocked_term("спам").await.unwrap();
    session.remove_blocked_term("t1").await.unwrap();
    session.delete_message("m1").await.unwrap();
    session.ban("1", Some(600), Some("спам")).await.unwrap();
    session.unban("1").await.unwrap();
    session.set_moderator("1", true).await.unwrap();
    session.set_moderator("1", false).await.unwrap();
    assert!(session.set_chat_mode(ChatMode::SlowMode, true, Some(10)).await.unwrap().slow_mode);
}

#[tokio::test]
async fn held_message_is_reported() {
    let rig = rig(Some(tokens("a"))).await;
    rig.accept_token("access-a").await;
    rig.twitch.connect();
    let _server = rig.connected().await;
    rig.mount(
        Mock::given(path("/helix/chat/messages")),
        ok(json!({ "data": [{ "message_id": "", "is_sent": false,
        "drop_reason": { "code": "msg_duplicate", "message": "Your message is identical" } }] })),
    )
    .await;
    let session = rig.twitch.session().unwrap();
    assert_eq!(
        session.send_message("тест", None).await,
        Err(Error::Rejected("Your message is identical".into()))
    );
    assert!(matches!(session.send_message(&"ї".repeat(501), None).await, Err(Error::Rejected(_))));
}
