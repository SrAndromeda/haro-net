//! The hub: one per device (0018, 0024). Serves its device over one WebSocket (protocol §1).

pub mod config;
pub mod session;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::response::Json;
use axum::routing::get;
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::Mutex;

pub use config::{Config, DeviceConfig, HubSettings};

/// What the hub knows about a connected device (for status and the registry heartbeat).
#[derive(Debug, Clone)]
pub struct SessionInfo {
    pub device_id: String,
    pub session: String,
    pub peer: SocketAddr,
    pub connected_at: Instant,
    pub frames_in: u64,
    pub frames_out: u64,
}

#[derive(Clone)]
pub struct Hub {
    inner: Arc<HubInner>,
}

struct HubInner {
    settings: HubSettings,
    devices: HashMap<String, DeviceConfig>,
    sessions: Mutex<HashMap<String, SessionInfo>>,
}

impl Hub {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        config.validate()?;
        let devices = config.device_map();
        Ok(Self {
            inner: Arc::new(HubInner {
                settings: config.hub,
                devices,
                sessions: Mutex::new(HashMap::new()),
            }),
        })
    }

    pub fn from_path(path: impl AsRef<std::path::Path>) -> anyhow::Result<Self> {
        Self::new(Config::load(path)?)
    }

    pub fn settings(&self) -> &HubSettings {
        &self.inner.settings
    }

    pub fn device(&self, device_id: &str) -> Option<&DeviceConfig> {
        self.inner.devices.get(device_id)
    }

    pub async fn sessions(&self) -> Vec<SessionInfo> {
        self.inner.sessions.lock().await.values().cloned().collect()
    }

    pub(crate) async fn attach_session(&self, info: SessionInfo) {
        self.inner
            .sessions
            .lock()
            .await
            .insert(info.device_id.clone(), info);
    }

    pub(crate) async fn detach_session(&self, device_id: &str) {
        self.inner.sessions.lock().await.remove(device_id);
    }

    pub(crate) async fn count_frames(&self, device_id: &str, incoming: bool) {
        if let Some(session) = self.inner.sessions.lock().await.get_mut(device_id) {
            if incoming {
                session.frames_in += 1;
            } else {
                session.frames_out += 1;
            }
        }
    }

    /// HTTP router: the device WebSocket (§1) plus a health endpoint.
    pub fn router(self) -> Router {
        Router::new()
            .route("/device", get(ws_device))
            .route("/healthz", get(healthz))
            .with_state(self)
    }

    /// Serve until the listener fails. `bind` uses port 0 in tests.
    pub async fn serve(self, listener: TcpListener) -> anyhow::Result<()> {
        let addr = listener.local_addr()?;
        tracing::info!(
            hub_id = %self.inner.settings.id,
            %addr,
            devices = self.inner.devices.len(),
            loopback = self.inner.settings.loopback,
            "haro-hub listening"
        );
        axum::serve(
            listener,
            self.router()
                .into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await?;
        Ok(())
    }

    pub async fn bind(&self, addr: &str) -> anyhow::Result<TcpListener> {
        Ok(TcpListener::bind(addr).await?)
    }
}

async fn ws_device(
    State(hub): State<Hub>,
    ws: WebSocketUpgrade,
    peer: axum::extract::ConnectInfo<SocketAddr>,
) -> impl axum::response::IntoResponse {
    let peer = peer.0;
    ws.on_upgrade(move |socket| async move {
        if let Err(err) = session::run(hub, socket, peer).await {
            tracing::debug!(%peer, error = %err, "session ended");
        }
    })
}

async fn healthz(State(hub): State<Hub>) -> Json<serde_json::Value> {
    let sessions = hub.sessions().await;
    Json(json!({
        "hub_id": hub.settings().id,
        "devices": sessions.iter().map(|s| json!({
            "device_id": s.device_id,
            "session": s.session,
            "frames_in": s.frames_in,
            "frames_out": s.frames_out,
        })).collect::<Vec<_>>(),
    }))
}
