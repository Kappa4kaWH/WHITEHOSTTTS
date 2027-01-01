#![allow(clippy::unwrap_used)]

use std::{sync::Arc, time::Duration};

use sa_core::{
    bus::{AppEvent, EventBus},
    model::Removed,
};
use sa_youtube::{
    Client, Endpoints, Error, Login, LoginStore, MemoryStore, SCOPE, Status, Youtube,
};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{body_partial_json, body_string_contains, header, method, path, query_param},
};

fn client() -> Client {
    Client { id: "id".into(), secret: "secret".into() }
}

fn login(expires_at: u64) -> Login {
    Login { client: client(), access: "old".into(), refresh: "refresh".into(), expires_at }
}

fn text(id: &str, body: &str) -> Value {
    json!({
        "id": id, "authorDetails": { "channelId": "UC9", "displayName": "@Оля" },
        "snippet": { "type": "textMessageEvent", "textMessageDetails": { "messageText": body } },
    })
}

async fn mount(server: &MockServer, verb: &str, route: &str, answer: Value) {
    Mock::given(method(verb))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer))
        .mount(server)
        .await;
}

async fn google() -> MockServer {
    let server = MockServer::start().await;
    mount(
        &server,
        "POST",
        "/token",
        json!({
            "access_token": "new", "expires_in": 3600, "refresh_token": "r2", "scope": SCOPE,
        }),
    )
    .await;
    mount(
        &server,
        "GET",
        "/channels",
        json!({ "items": [{ "id": "UC1", "snippet": { "title": "Канал" } }] }),
    )
    .await;
    server
}

async fn live(server: &MockServer) {
    mount(
        server,
        "GET",
        "/liveBroadcasts",
        json!({
            "items": [{ "snippet": { "title": "Стрім", "liveChatId": "chat" } }],
        }),
    )
    .await;
}

fn youtube(server: &MockServer, store: Arc<MemoryStore>) -> (Youtube, EventBus) {
    let bus = EventBus::default();
    let endpoints = Endpoints {
        consent: "https://accounts.google.com/o/oauth2/v2/auth".into(),
        auth: server.uri(),
        api: server.uri(),
    };
    let runtime = tokio::runtime::Handle::current();
    (Youtube::new(endpoints, store, bus.clone(), runtime).unwrap(), bus)
}

async fn until(youtube: &Youtube, wanted: impl Fn(&Status) -> bool) -> Status {
    let mut status = youtube.status();
    let found = tokio::time::timeout(Duration::from_secs(5), status.wait_for(wanted)).await;
    found.unwrap().unwrap().clone()
}

async fn next(events: &mut sa_core::bus::Subscription) -> AppEvent {
    tokio::time::timeout(Duration::from_secs(5), events.next()).await.unwrap().unwrap()
}

#[tokio::test]
async fn browser_sign_in_ignores_strangers_and_waits_for_broadcast() {
    let server = google().await;
    mount(&server, "GET", "/liveBroadcasts", json!({ "items": [] })).await;
    let store = Arc::new(MemoryStore::default());
    let (youtube, _bus) = youtube(&server, store.clone());
    youtube.sign_in(client());
    let Status::AwaitingUser { url } =
        until(&youtube, |s| matches!(s, Status::AwaitingUser { .. })).await
    else {
        unreachable!()
    };
    let url = url::Url::parse(&url).unwrap();
    let param = |name: &str| url.query_pairs().find(|(k, _)| k == name).unwrap().1.into_owned();
    assert_eq!(param("scope"), SCOPE);
    let back = param("redirect_uri");
    let stranger = reqwest::get(format!("{back}/?state=wrong&code=evil")).await.unwrap();
    assert_eq!(stranger.status(), 404);
    let done = reqwest::get(format!("{back}/?state={}&code=good", param("state"))).await.unwrap();
    assert!(done.text().await.unwrap().contains("Готово"));
    until(&youtube, |s| matches!(s, Status::Waiting { account } if account.name == "Канал")).await;
    assert_eq!(store.load().unwrap().unwrap().refresh, "r2");
    let requests = server.received_requests().await.unwrap();
    let exchange = requests.iter().find(|r| r.url.path() == "/token").unwrap();
    let body = String::from_utf8_lossy(&exchange.body).into_owned();
    assert!(body.contains("code=good") && body.contains("code_verifier="));
}

#[tokio::test]
async fn expired_token_is_refreshed_and_chat_resumes_from_its_place() {
    let server = google().await;
    live(&server).await;
    Mock::given(method("GET"))
        .and(path("/liveChat/messages/stream"))
        .and(header("Authorization", "Bearer new"))
        .respond_with(|request: &Request| {
            let page = request.url.query_pairs().find(|(k, _)| k == "pageToken");
            let body = match page.as_ref().map(|(_, v)| v.as_ref()) {
                None => json!([
                    { "nextPageToken": "p1", "items": [text("m1", "Давнє")] },
                    { "nextPageToken": "p2", "items": [text("m2", "Нове")] },
                ]),
                Some("p2") => json!([{ "nextPageToken": "p3", "items": [{
                    "id": "x", "snippet": {
                        "type": "messageDeletedEvent",
                        "messageDeletedDetails": { "deletedMessageId": "m2" },
                    },
                }] }]),
                _ => json!([{ "offlineAt": "2027-01-01T00:00:00Z" }]),
            };
            ResponseTemplate::new(200).set_body_json(body)
        })
        .mount(&server)
        .await;
    let store = Arc::new(MemoryStore::default());
    store.save(&login(0)).unwrap();
    let (youtube, bus) = youtube(&server, store.clone());
    let mut events = bus.subscribe();
    youtube.connect();
    for (body, speech) in [("Давнє", ""), ("Нове", "Нове")] {
        let AppEvent::Chat(message) = next(&mut events).await else { panic!("not a message") };
        assert_eq!((message.text.as_str(), message.speech.as_str()), (body, speech));
    }
    assert!(matches!(*youtube.status().borrow(), Status::Connected { .. }));
    // Друге підключення відбувається щонайменше через 5 секунд після першого.
    let event = tokio::time::timeout(Duration::from_secs(8), events.next()).await.unwrap();
    let Some(AppEvent::Removal(removal)) = event else { panic!("not a removal") };
    assert_eq!(removal.removed, Removed::Message("m2".into()));
    assert_eq!(store.load().unwrap().unwrap().access, "new");
}

#[tokio::test]
async fn moderation_uses_the_active_chat() {
    let server = google().await;
    live(&server).await;
    Mock::given(path("/liveChat/messages/stream"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{ "items": [] }])))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/liveChat/bans"))
        .and(body_partial_json(json!({ "snippet": {
            "liveChatId": "chat", "type": "temporary", "banDurationSeconds": "600",
            "bannedUserDetails": { "channelId": "UC9" },
        }})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "ban1" })))
        .expect(1)
        .mount(&server)
        .await;
    for (route, id) in [("/liveChat/bans", "ban1"), ("/liveChat/messages", "m1")] {
        Mock::given(method("DELETE"))
            .and(path(route))
            .and(query_param("id", id))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
    }
    Mock::given(method("POST"))
        .and(path("/liveChat/messages"))
        .and(body_string_contains("Вітаю"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "m5" })))
        .expect(1)
        .mount(&server)
        .await;
    let store = Arc::new(MemoryStore::default());
    store.save(&login(u64::MAX)).unwrap();
    let (youtube, _bus) = youtube(&server, store);
    assert_eq!(youtube.session().err(), Some(Error::SignedOut));
    youtube.connect();
    until(&youtube, |s| matches!(s, Status::Connected { .. })).await;
    let session = youtube.session().unwrap();
    session.send_message("Вітаю").await.unwrap();
    session.delete_message("m1").await.unwrap();
    session.ban("UC9", Some(600)).await.unwrap();
    session.unban("UC9").await.unwrap();
    assert_eq!(session.unban("UC9").await, Err(Error::UnknownBan));
}

#[tokio::test]
async fn quota_and_revoked_login_are_explained() {
    for (status, route, answer, expected) in [
        (
            403,
            "/liveBroadcasts",
            json!({ "error": { "errors": [{ "reason": "quotaExceeded" }] } }),
            "quota",
        ),
        (400, "/token", json!({ "error": "invalid_grant" }), "auth_expired"),
    ] {
        let server = MockServer::start().await;
        Mock::given(path(route))
            .respond_with(ResponseTemplate::new(status).set_body_json(answer))
            .mount(&server)
            .await;
        mount(&server, "GET", "/channels", json!({ "items": [{ "id": "UC1" }] })).await;
        let store = Arc::new(MemoryStore::default());
        store.save(&login(if expected == "quota" { u64::MAX } else { 0 })).unwrap();
        let (youtube, _bus) = youtube(&server, store.clone());
        youtube.connect();
        let status = until(&youtube, |s| {
            matches!(s, Status::Reconnecting { .. } | Status::SignedOut { error: Some(_) })
        })
        .await;
        let (Status::Reconnecting { error, .. } | Status::SignedOut { error: Some(error) }) =
            status
        else {
            unreachable!()
        };
        assert_eq!(error.code(), expected);
        assert_eq!(store.load().unwrap().is_some(), expected == "quota");
    }
}
