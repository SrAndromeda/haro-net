//! The registry: device → hub mapping, hub config, admin panel (0029, 0030).
//!
//! Not in the audio path. Devices use it at boot and when their cached hub fails; hubs heartbeat for
//! config; humans edit the mapping in the panel.

pub mod admin;
pub mod api;
pub mod config;
pub mod store;

use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

pub use config::RegistryConfig;
pub use store::{Device, HubState, State, Store};

#[derive(Clone)]
pub struct Registry {
    inner: Arc<Inner>,
}

struct Inner {
    config: RegistryConfig,
    store: Mutex<Store>,
}

impl Registry {
    pub fn new(config: RegistryConfig) -> anyhow::Result<Self> {
        config.validate()?;
        let mut store = Store::open(&config.data)?;
        store.sync_hubs(&config.hubs)?;
        Ok(Self {
            inner: Arc::new(Inner {
                config,
                store: Mutex::new(store),
            }),
        })
    }

    pub fn from_path(path: impl AsRef<std::path::Path>) -> anyhow::Result<Self> {
        Self::new(RegistryConfig::load(path)?)
    }

    pub fn admin_key(&self) -> &str {
        &self.inner.config.admin_key
    }

    pub fn listen(&self) -> &str {
        &self.inner.config.listen
    }

    pub(crate) fn store(&self) -> &Mutex<Store> {
        &self.inner.store
    }

    pub fn router(self) -> Router {
        Router::new()
            .route("/", get(admin::root))
            .route("/api/v1/health", get(api::health))
            .route("/api/v1/enroll", post(api::enroll))
            .route("/api/v1/devices/{device_id}/hub", get(api::device_hub))
            .route("/api/v1/hubs/{hub_id}/heartbeat", post(api::heartbeat))
            .route("/admin", get(admin::index))
            .route("/admin/login", get(admin::login_page))
            .route("/admin/login", post(admin::login))
            .route("/admin/logout", post(admin::logout))
            .route("/admin/devices/{device_id}", post(admin::update_device))
            .with_state(self)
    }

    pub async fn serve(self, listener: TcpListener) -> anyhow::Result<()> {
        let addr = listener.local_addr()?;
        let hubs = self.inner.config.hubs.len();
        let data = self.inner.config.data.clone();
        tracing::info!(%addr, hubs, %data, "haro-registry listening");
        axum::serve(listener, self.router()).await?;
        Ok(())
    }

    pub async fn bind(&self, addr: &str) -> anyhow::Result<TcpListener> {
        Ok(TcpListener::bind(addr).await?)
    }

    pub async fn snapshot(&self) -> State {
        self.inner.store.lock().await.state().clone()
    }

    /// Delete a device, which revokes its PSK (0030). Also what the panel does.
    pub async fn delete_device(&self, device_id: &str) -> anyhow::Result<store::Outcome> {
        self.inner.store.lock().await.delete_device(device_id)
    }
}
