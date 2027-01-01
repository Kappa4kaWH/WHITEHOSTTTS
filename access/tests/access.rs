#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use sa_access::{Access, Error, Grant, GrantStore, MemoryStore, Status};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, method, path},
};

const DAY: u64 = 24 * 3600;

fn ago(seconds: u64) -> u64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() - seconds
}

fn store(confirmed_at: u64) -> Arc<MemoryStore> {
    let store = MemoryStore::default();
    store.save(&Grant { token: "t".into(), confirmed_at }).unwrap();
    Arc::new(store)
}

async fn server(route: &str, request: Value, status: u16, answer: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(route))
        .and(body_json(request))
        .respond_with(ResponseTemplate::new(status).set_body_json(answer))
        .mount(&server)
        .await;
    server
}

async fn checked(server: &MockServer, store: &Arc<MemoryStore>) -> Status {
    let access = Access::new(Some(&server.uri()), store.clone()).unwrap();
    access.check().await;
    access.status().borrow().clone()
}

#[tokio::test]
async fn code_opens_access_and_is_remembered() {
    let server =
        server("/v1/activate", json!({ "code": "AB" }), 200, json!({ "token": "t" })).await;
    let store = Arc::new(MemoryStore::default());
    let access = Access::new(Some(&server.uri()), store.clone()).unwrap();
    access.check().await;
    assert_eq!(*access.status().borrow(), Status::Locked { error: None });
    access.activate("AB").await.unwrap();
    assert!(access.is_open());
    assert_eq!(store.load().unwrap().unwrap().token, "t");
}

#[tokio::test]
async fn refusals_are_explained() {
    for (answer, expected) in [("used", Error::Used), ("expired", Error::Expired)] {
        let server =
            server("/v1/activate", json!({ "code": "AB" }), 403, json!({ "error": answer })).await;
        let access = Access::new(Some(&server.uri()), Arc::new(MemoryStore::default())).unwrap();
        assert_eq!(access.activate("AB").await, Err(expected));
        assert!(!access.is_open());
    }
}

#[tokio::test]
async fn revoked_access_is_forgotten() {
    let server =
        server("/v1/check", json!({ "token": "t" }), 200, json!({ "active": false })).await;
    let store = store(ago(0));
    assert_eq!(checked(&server, &store).await, Status::Locked { error: Some(Error::Revoked) });
    assert!(store.load().unwrap().is_none());
}

#[tokio::test]
async fn broken_server_keeps_access_only_for_a_while() {
    let server = server("/v1/check", json!({ "token": "t" }), 500, json!({})).await;
    assert_eq!(checked(&server, &store(ago(DAY))).await, Status::Open);
    for confirmed_at in [ago(4 * DAY), ago(0) + DAY] {
        let store = store(confirmed_at);
        assert!(matches!(checked(&server, &store).await, Status::Unverified { .. }));
        assert!(store.load().unwrap().is_some());
    }
}

#[tokio::test]
async fn success_renews_the_confirmation() {
    let server = server("/v1/check", json!({ "token": "t" }), 200, json!({ "active": true })).await;
    let store = store(ago(9 * DAY));
    assert_eq!(checked(&server, &store).await, Status::Open);
    assert!(store.load().unwrap().unwrap().confirmed_at >= ago(60));
}

#[tokio::test]
async fn build_without_server_is_open() {
    assert!(Access::new(None, Arc::new(MemoryStore::default())).unwrap().is_open());
}
