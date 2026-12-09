//! Hub configuration: one TOML file per hub (0030 will push it from the registry later).

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

fn default_listen() -> String {
    "127.0.0.1:8787".to_owned()
}

fn default_ping_secs() -> u64 {
    10
}

fn default_heartbeat_secs() -> u64 {
    15
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub hub: HubSettings,
    /// Devices this hub serves. Enrolled at the registry (0030) or, without a registry, written here.
    #[serde(default)]
    pub devices: Vec<DeviceConfig>,
    /// When present, the registry is the source of truth and pushes the device list (0030 §2).
    #[serde(default)]
    pub registry: Option<RegistryLink>,
}

/// The hub → registry link: heartbeat + config fetch (0030 §2, §4).
#[derive(Debug, Clone, Deserialize)]
pub struct RegistryLink {
    /// e.g. `http://192.168.1.10:8790`.
    pub url: String,
    /// Per-hub key issued by the registry.
    pub key: String,
    #[serde(default = "default_heartbeat_secs")]
    pub heartbeat_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HubSettings {
    /// `hub-` + 6 hex chars, e.g. `hub-4f2a19`.
    pub id: String,
    #[serde(default = "default_listen")]
    pub listen: String,
    /// Echo microphone frames back at playback speed. Development aid, not a feature.
    #[serde(default)]
    pub loopback: bool,
    /// WebSocket keepalive interval (§6).
    #[serde(default = "default_ping_secs")]
    pub ping_secs: u64,
    /// If set, microphone audio from each session is written here as `{device}-{session}.wav`
    /// (16 kHz mono PCM16). The first step towards STT, and the only way to hear a real device.
    #[serde(default)]
    pub record_dir: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceConfig {
    /// `haro-` + last three MAC bytes, lowercase hex (§2).
    pub id: String,
    /// 32-byte pre-shared key, 64 hex chars (0031).
    pub psk: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub room: String,
    /// Enrolled but not yet named in the panel; harmless here.
    #[serde(default)]
    pub pending: bool,
}

impl DeviceConfig {
    pub fn psk_bytes(&self) -> anyhow::Result<Vec<u8>> {
        let bytes = hex::decode(&self.psk)
            .map_err(|e| anyhow::anyhow!("device {}: psk is not hex: {e}", self.id))?;
        anyhow::ensure!(
            bytes.len() == 32,
            "device {}: psk must be 32 bytes (64 hex chars), got {}",
            self.id,
            bytes.len()
        );
        Ok(bytes)
    }
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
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
            self.hub.id.starts_with("hub-"),
            "hub.id must start with `hub-`"
        );
        let mut ids = std::collections::HashSet::new();
        for device in &self.devices {
            anyhow::ensure!(
                device.id.starts_with("haro-"),
                "device id `{}` must look like `haro-a1b2c3`",
                device.id
            );
            anyhow::ensure!(
                ids.insert(&device.id),
                "duplicate device id `{}`",
                device.id
            );
            device.psk_bytes()?;
        }
        Ok(())
    }

    pub fn device_map(&self) -> HashMap<String, DeviceConfig> {
        self.devices
            .iter()
            .map(|d| (d.id.clone(), d.clone()))
            .collect()
    }
}
