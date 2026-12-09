//! The hub: one per device (0018, 0024). Serves its device over one WebSocket (protocol §1).

pub mod config;
pub mod heartbeat;
pub mod record;
pub mod session;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::response::Json;
use axum::routing::get;
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock};

pub use config::{Config, DeviceConfig, HubSettings, RegistryLink};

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
    registry: Option<RegistryLink>,
    /// Swappable: the registry is the source of truth when configured (0030 §2).
    devices: RwLock<HashMap<String, DeviceConfig>>,
    config_version: AtomicU64,
    sessions: Mutex<HashMap<String, SessionInfo>>,
}

impl Hub {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        config.validate()?;
        let devices = config.device_map();
        let registry = config.registry.clone();
        Ok(Self {
            inner: Arc::new(HubInner {
                settings: config.hub,
                registry,
                devices: RwLock::new(devices),
                config_version: AtomicU64::new(0),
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

    pub fn registry(&self) -> Option<&RegistryLink> {
        self.inner.registry.as_ref()
    }

    pub async fn device(&self, device_id: &str) -> Option<DeviceConfig> {
        self.inner.devices.read().await.get(device_id).cloned()
    }

    pub async fn device_ids(&self) -> Vec<String> {
        let devices = self.inner.devices.read().await;
        let mut ids: Vec<String> = devices.keys().cloned().collect();
        ids.sort();
        ids
    }

    pub fn config_version(&self) -> u64 {
        self.inner.config_version.load(Ordering::Relaxed)
    }

    /// Apply config pushed by the registry. Returns true when something changed.
    pub async fn apply_config(&self, version: u64, devices: Vec<DeviceConfig>) -> bool {
        if version <= self.config_version() {
            return false;
        }
        let next: HashMap<String, DeviceConfig> =
            devices.into_iter().map(|d| (d.id.clone(), d)).collect();
        let mut current = self.inner.devices.write().await;
        let added: Vec<String> = next
            .keys()
            .filter(|id| !current.contains_key(*id))
            .cloned()
            .collect();
        let removed: Vec<String> = current
            .keys()
            .filter(|id| !next.contains_key(*id))
            .cloned()
            .collect();
        let changed = !added.is_empty() || !removed.is_empty() || next.len() != current.len();
        *current = next;
        self.inner.config_version.store(version, Ordering::Relaxed);
        if changed {
            tracing::info!(
                config_version = version,
                devices = current.len(),
                added = ?added,
                removed = ?removed,
                "hub config applied from registry"
            );
        } else {
            tracing::debug!(config_version = version, "hub config unchanged");
        }
        changed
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
        let devices = self.inner.devices.read().await.len();
        let registry = self.inner.registry.is_some();
        let loopback = self.inner.settings.loopback;
        let hub_id = self.inner.settings.id.clone();
        tracing::info!(%hub_id, %addr, devices, loopback, registry, "haro-hub listening");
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
