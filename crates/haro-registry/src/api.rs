//! Device-facing and hub-facing JSON APIs (0030 API sketch).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use crate::Registry;
use crate::store::Outcome;

pub const HUB_KEY_HEADER: &str = "x-haro-hub-key";

fn error(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({ "error": code }))).into_response()
}

#[derive(Debug, Deserialize)]
pub struct EnrollRequest {
    pub device_id: String,
    #[serde(default)]
    pub fw: String,
}

/// `POST /api/v1/enroll` — trust-on-first-use; the PSK is returned exactly once (0030).
pub async fn enroll(
    State(registry): State<Registry>,
    Json(request): Json<EnrollRequest>,
) -> Response {
    let mut store = registry.store().lock().await;
    match store.enroll(&request.device_id, &request.fw) {
        Ok((Outcome::Enrolled, Some(psk))) => {
            let hub = store
                .device(&request.device_id)
                .and_then(|device| store.hub(&device.hub_id))
                .map(|hub| json!({ "hub_id": hub.id, "url": hub.url }));
            match hub {
                Some(hub) => {
                    tracing::info!(device_id = %request.device_id, fw = %request.fw, "enrolled device");
                    (
                        StatusCode::CREATED,
                        Json(json!({
                            "device_id": request.device_id,
                            "psk": psk,
                            "hub": hub,
                        })),
                    )
                        .into_response()
                }
                None => error(StatusCode::SERVICE_UNAVAILABLE, "no_hub"),
            }
        }
        Ok((Outcome::AlreadyEnrolled, _)) => error(StatusCode::CONFLICT, "already_enrolled"),
        Ok((Outcome::NoHub, _)) => error(StatusCode::SERVICE_UNAVAILABLE, "no_hub"),
        Ok(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "unexpected"),
        Err(err) => {
            tracing::warn!(error = %err, "enroll failed");
            error(StatusCode::BAD_REQUEST, "invalid_device_id")
        }
    }
}

/// `GET /api/v1/devices/{id}/hub` — no secrets, used at boot and after 4404 (protocol §2).
pub async fn device_hub(
    State(registry): State<Registry>,
    Path(device_id): Path<String>,
) -> Response {
    let store = registry.store().lock().await;
    let Some(device) = store.device(&device_id) else {
        return error(StatusCode::NOT_FOUND, "unknown_device");
    };
    let Some(hub) = store.hub(&device.hub_id) else {
        return error(StatusCode::NOT_FOUND, "unknown_hub");
    };
    Json(json!({
        "url": hub.url,
        "hub_id": hub.id,
        "name": device.name,
        "room": device.room,
    }))
    .into_response()
}

#[derive(Debug, Deserialize, Default)]
pub struct HeartbeatRequest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub devices: Vec<String>,
}

/// `POST /api/v1/hubs/{hub_id}/heartbeat` — authenticated with the per-hub key, returns the config
/// the hub must apply (0030 §2).
pub async fn heartbeat(
    State(registry): State<Registry>,
    Path(hub_id): Path<String>,
    headers: HeaderMap,
    Json(request): Json<HeartbeatRequest>,
) -> Response {
    let presented = headers
        .get(HUB_KEY_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();

    let mut store = registry.store().lock().await;
    let Some(hub) = store.hub(&hub_id) else {
        return error(StatusCode::NOT_FOUND, "unknown_hub");
    };
    if !constant_time_eq(hub.key.as_bytes(), presented.as_bytes()) {
        tracing::warn!(hub_id = %hub_id, "bad hub key");
        return error(StatusCode::UNAUTHORIZED, "bad_hub_key");
    }

    match store.heartbeat(&hub_id, &request.version, &request.devices) {
        Ok(Outcome::Updated) => Json(store.hub_config(&hub_id)).into_response(),
        Ok(_) => error(StatusCode::NOT_FOUND, "unknown_hub"),
        Err(err) => {
            tracing::warn!(error = %err, "heartbeat failed");
            error(StatusCode::INTERNAL_SERVER_ERROR, "heartbeat_failed")
        }
    }
}

/// `GET /api/v1/health`
pub async fn health(State(registry): State<Registry>) -> Response {
    let store = registry.store().lock().await;
    Json(json!({
        "ok": true,
        "devices": store.state().devices.len(),
        "hubs": store.state().hubs.len(),
        "config_version": store.state().config_version,
    }))
    .into_response()
}

/// Compare without leaking the position of the first difference.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_behaves() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secrez"));
        assert!(!constant_time_eq(b"secret", b"secret "));
    }
}
