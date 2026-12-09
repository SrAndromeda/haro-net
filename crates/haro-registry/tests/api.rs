//! The registry's HTTP surface, exercised in-process (no sockets, no network).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use haro_registry::config::{HubConfig, RegistryConfig};
use haro_registry::{Registry, Store};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const ADMIN_KEY: &str = "admin-key-for-tests";
const HUB_KEY: &str = "hub-key-for-tests";
static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "haro-registry-api-{name}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("registry.json")
}

async fn app(name: &str) -> (Registry, Router, PathBuf) {
    let path = temp_path(name);
    let config = RegistryConfig {
        listen: "127.0.0.1:0".to_owned(),
        admin_key: ADMIN_KEY.to_owned(),
        data: path.display().to_string(),
        hubs: vec![HubConfig {
            id: "hub-dev".to_owned(),
            url: "ws://127.0.0.1:8787/device".to_owned(),
            key: HUB_KEY.to_owned(),
            name: "Dev".to_owned(),
        }],
    };
    let registry = Registry::new(config).expect("registry");
    let router = registry.clone().router();
    (registry, router, path)
}

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

async fn post(router: &Router, uri: &str, body: &str) -> axum::response::Response {
    router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn post_with_key(
    router: &Router,
    uri: &str,
    key: &str,
    body: &str,
) -> axum::response::Response {
    router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-haro-hub-key", key)
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn get(router: &Router, uri: &str) -> axum::response::Response {
    router
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn enroll_then_lookup_then_heartbeat() {
    let (_registry, router, _path) = app("flow").await;

    // Enrollment: the only time the PSK travels.
    let response = post(
        &router,
        "/api/v1/enroll",
        r#"{"device_id":"haro-a1b2c3","fw":"0.1.0"}"#,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let enrolled = body_json(response).await;
    let psk = enrolled["psk"].as_str().expect("psk").to_owned();
    assert_eq!(psk.len(), 64);
    assert_eq!(enrolled["hub"]["hub_id"], "hub-dev");
    assert_eq!(enrolled["hub"]["url"], "ws://127.0.0.1:8787/device");

    // Second enrollment is refused: deleting in the panel is the way to rotate (0030).
    let again = post(&router, "/api/v1/enroll", r#"{"device_id":"haro-a1b2c3"}"#).await;
    assert_eq!(again.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(again).await["error"], "already_enrolled");

    // Lookup carries no secrets.
    let lookup = get(&router, "/api/v1/devices/haro-a1b2c3/hub").await;
    assert_eq!(lookup.status(), StatusCode::OK);
    let hub = body_json(lookup).await;
    assert_eq!(hub["url"], "ws://127.0.0.1:8787/device");
    assert!(hub.get("psk").is_none());

    let unknown = get(&router, "/api/v1/devices/haro-ffffff/hub").await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);

    // Wrong hub key: rejected.
    let unauthorized = post_with_key(
        &router,
        "/api/v1/hubs/hub-dev/heartbeat",
        "not-the-key",
        r#"{"version":"0.1.0"}"#,
    )
    .await;
    assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);

    // Heartbeat returns the config, PSKs included: the hub needs them to authenticate (§3).
    let heartbeat = post_with_key(
        &router,
        "/api/v1/hubs/hub-dev/heartbeat",
        HUB_KEY,
        r#"{"version":"0.1.0","devices":["haro-a1b2c3"]}"#,
    )
    .await;
    assert_eq!(heartbeat.status(), StatusCode::OK);
    let config = body_json(heartbeat).await;
    assert_eq!(config["hub_id"], "hub-dev");
    let devices = config["devices"].as_array().expect("devices");
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0]["id"], "haro-a1b2c3");
    assert_eq!(devices[0]["psk"], psk.as_str());
    assert!(config["config_version"].as_u64().unwrap() >= 1);

    let health = body_json(get(&router, "/api/v1/health").await).await;
    assert_eq!(health["ok"], true);
    assert_eq!(health["devices"], 1);
}

#[tokio::test]
async fn invalid_device_id_is_rejected() {
    let (_registry, router, _path) = app("badid").await;
    let response = post(&router, "/api/v1/enroll", r#"{"device_id":"esp32"}"#).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn admin_panel_requires_the_key() {
    let (_registry, router, _path) = app("admin").await;

    // Unauthenticated access bounces to the login page.
    let index = get(&router, "/admin").await;
    assert_eq!(index.status(), StatusCode::SEE_OTHER);
    assert_eq!(index.headers()[header::LOCATION], "/admin/login");

    // Wrong key: page again, no cookie.
    let bad = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("key=nope"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(bad.headers().get(header::SET_COOKIE).is_none());

    // Right key: session cookie.
    let good = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("key={ADMIN_KEY}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(good.status(), StatusCode::SEE_OTHER);
    let cookie = good.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    assert!(cookie.starts_with("haro_admin="));

    // Enroll so the panel has something to show, then load it.
    post(
        &router,
        "/api/v1/enroll",
        r#"{"device_id":"haro-a1b2c3","fw":"0.1.0"}"#,
    )
    .await;
    let page = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/admin")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    let html = String::from_utf8(
        page.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("haro-a1b2c3"));
    assert!(html.contains("pendiente"));
}

#[tokio::test]
async fn admin_can_name_move_and_delete_a_device() {
    let (registry, router, _path) = app("admin-edit").await;
    post(&router, "/api/v1/enroll", r#"{"device_id":"haro-a1b2c3"}"#).await;
    let cookie = format!("haro_admin={}", login_cookie(&router).await);

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/devices/haro-a1b2c3")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "name=Cocina&room=kitchen&hub_id=hub-dev&action=save",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);

    let device = registry.snapshot().await.devices["haro-a1b2c3"].clone();
    assert_eq!(device.name, "Cocina");
    assert_eq!(device.room, "kitchen");
    assert!(!device.pending);

    // Delete revokes the PSK.
    let psk_before = device.psk.clone();
    assert!(!psk_before.is_empty());
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/devices/haro-a1b2c3")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("action=delete"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert!(
        !registry
            .snapshot()
            .await
            .devices
            .contains_key("haro-a1b2c3")
    );

    // Deletion is durable: the PSK is gone from the state file too.
    let reopened = Store::open(&_path).unwrap();
    assert!(reopened.device("haro-a1b2c3").is_none());
}

async fn login_cookie(router: &Router) -> String {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/login")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("key={ADMIN_KEY}")))
                .unwrap(),
        )
        .await
        .unwrap();
    response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .trim_start_matches("haro_admin=")
        .to_owned()
}

#[test]
fn json_roundtrip_of_the_state_file() {
    let path = temp_path("roundtrip");
    let mut store = Store::open(&path).unwrap();
    store
        .sync_hubs(&[HubConfig {
            id: "hub-dev".to_owned(),
            url: "ws://x/device".to_owned(),
            key: "k".to_owned(),
            name: "Dev".to_owned(),
        }])
        .unwrap();
    store.enroll("haro-a1b2c3", "0.1.0").unwrap();
    let reopened = Store::open(&path).unwrap();
    assert_eq!(reopened.state().devices.len(), 1);
    assert_eq!(reopened.state().hubs.len(), 1);
    let raw = std::fs::read_to_string(&path).unwrap();
    let json: Value = serde_json::from_str(&raw).unwrap();
    assert!(json["devices"]["haro-a1b2c3"]["psk"].is_string());
    assert_eq!(json!({}), json!({}));
}
