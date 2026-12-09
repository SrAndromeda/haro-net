//! Registry configuration (decisions 0029, 0030).

use serde::Deserialize;

fn default_listen() -> String {
    "127.0.0.1:8790".to_owned()
}

fn default_data() -> String {
    "registry.json".to_owned()
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegistryConfig {
    #[serde(default = "default_listen")]
    pub listen: String,
    /// Shared secret for the admin panel and config APIs (0030 §4). Required.
    pub admin_key: String,
    /// Where devices and hubs are persisted. JSON, rewritten atomically (0033).
    #[serde(default = "default_data")]
    pub data: String,
    /// Hubs known to this registry, with the key each one uses for its heartbeat.
    #[serde(default)]
    pub hubs: Vec<HubConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HubConfig {
    /// `hub-` + 6 hex chars.
    pub id: String,
    /// WebSocket URL the device should use, e.g. `ws://192.168.1.20:8787/device`.
    pub url: String,
    /// Per-hub key for heartbeat/config calls (0030 §4).
    pub key: String,
    #[serde(default)]
    pub name: String,
}

impl RegistryConfig {
    pub fn load(path: impl AsRef<std::path::Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let raw = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("cannot read {}: {e}", path.display()))?;
        let config: Self = toml::from_str(&raw)
            .map_err(|e| anyhow::anyhow!("cannot parse {}: {e}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.admin_key.len() >= 16,
            "admin_key must be at least 16 characters; generate one with `openssl rand -hex 24`"
        );
        for hub in &self.hubs {
            anyhow::ensure!(
                hub.id.starts_with("hub-"),
                "hub id `{}` must start with `hub-`",
                hub.id
            );
            anyhow::ensure!(!hub.url.is_empty(), "hub `{}` has an empty url", hub.id);
            anyhow::ensure!(!hub.key.is_empty(), "hub `{}` has an empty key", hub.id);
        }
        Ok(())
    }
}
