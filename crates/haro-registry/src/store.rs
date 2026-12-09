//! Persistent state: devices, hubs and the config version.
//!
//! One JSON file, rewritten atomically (temp file + rename) on every mutation. Small enough that the
//! whole state fits in memory; SQLite can replace this without changing the API.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    /// `haro-` + last three MAC bytes (§2).
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub room: String,
    /// 64 hex chars, handed to the device once at enrollment (0030, 0031).
    pub psk: String,
    pub hub_id: String,
    #[serde(default)]
    pub fw: String,
    /// Enrolled but not yet named in the panel.
    #[serde(default)]
    pub pending: bool,
    #[serde(default)]
    pub enrolled_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HubState {
    pub id: String,
    pub url: String,
    pub key: String,
    #[serde(default)]
    pub name: String,
    /// Last heartbeat, unix seconds.
    #[serde(default)]
    pub last_seen: u64,
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub config_version: u64,
    #[serde(default)]
    pub devices: BTreeMap<String, Device>,
    #[serde(default)]
    pub hubs: BTreeMap<String, HubState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Fresh enrollment: the PSK was just created.
    Enrolled,
    /// The device id already exists (re-enrollment needs a delete first, 0030).
    AlreadyEnrolled,
    /// No hub available to assign.
    NoHub,
    Updated,
    NotFound,
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    state: State,
}

impl Store {
    pub fn open(path: impl Into<PathBuf>) -> anyhow::Result<Self> {
        let path = path.into();
        let state = if path.exists() {
            let raw = std::fs::read_to_string(&path)
                .map_err(|e| anyhow::anyhow!("cannot read {}: {e}", path.display()))?;
            serde_json::from_str(&raw)
                .map_err(|e| anyhow::anyhow!("cannot parse {}: {e}", path.display()))?
        } else {
            State::default()
        };
        Ok(Self { path, state })
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn device(&self, id: &str) -> Option<&Device> {
        self.state.devices.get(id)
    }

    pub fn hub(&self, id: &str) -> Option<&HubState> {
        self.state.hubs.get(id)
    }

    /// Seed/refresh hubs from the config file. Their keys and URLs are config, not panel state.
    pub fn sync_hubs(&mut self, hubs: &[crate::config::HubConfig]) -> anyhow::Result<()> {
        let mut changed = false;
        for hub in hubs {
            let entry = self.state.hubs.entry(hub.id.clone()).or_insert_with(|| {
                changed = true;
                HubState {
                    id: hub.id.clone(),
                    url: hub.url.clone(),
                    key: hub.key.clone(),
                    name: hub.name.clone(),
                    last_seen: 0,
                    version: String::new(),
                }
            });
            if entry.url != hub.url || entry.key != hub.key || entry.name != hub.name {
                entry.url = hub.url.clone();
                entry.key = hub.key.clone();
                entry.name = hub.name.clone();
                changed = true;
            }
        }
        if changed {
            self.bump_and_save()?;
        }
        Ok(())
    }

    /// Assign the least-loaded hub to a new device (tie-break by hub id, for determinism).
    fn pick_hub(&self) -> Option<&HubState> {
        let mut hubs: Vec<&HubState> = self
            .state
            .hubs
            .values()
            .filter(|h| !h.url.is_empty())
            .collect();
        if hubs.is_empty() {
            return None;
        }
        hubs.sort_by_key(|hub| {
            let load = self
                .state
                .devices
                .values()
                .filter(|d| d.hub_id == hub.id)
                .count();
            (load, hub.id.clone())
        });
        hubs.first().copied()
    }

    /// Trust-on-first-use enrollment (0030 §4). Returns the fresh PSK.
    pub fn enroll(
        &mut self,
        device_id: &str,
        fw: &str,
    ) -> anyhow::Result<(Outcome, Option<String>)> {
        anyhow::ensure!(is_device_id(device_id), "invalid device id `{device_id}`");
        if self.state.devices.contains_key(device_id) {
            return Ok((Outcome::AlreadyEnrolled, None));
        }
        let Some(hub) = self.pick_hub().cloned() else {
            return Ok((Outcome::NoHub, None));
        };
        let psk = hex::encode(rand::random::<[u8; 32]>());
        self.state.devices.insert(
            device_id.to_owned(),
            Device {
                id: device_id.to_owned(),
                name: String::new(),
                room: String::new(),
                psk: psk.clone(),
                hub_id: hub.id,
                fw: fw.to_owned(),
                pending: true,
                enrolled_at: now_secs(),
            },
        );
        self.bump_and_save()?;
        Ok((Outcome::Enrolled, Some(psk)))
    }

    pub fn update_device(
        &mut self,
        id: &str,
        name: Option<&str>,
        room: Option<&str>,
        hub_id: Option<&str>,
    ) -> anyhow::Result<Outcome> {
        let Some(device) = self.state.devices.get_mut(id) else {
            return Ok(Outcome::NotFound);
        };
        if let Some(hub_id) = hub_id
            && !self.state.hubs.contains_key(hub_id)
        {
            return Ok(Outcome::NotFound);
        }
        if let Some(name) = name {
            device.name = name.trim().to_owned();
        }
        if let Some(room) = room {
            device.room = room.trim().to_owned();
        }
        if let Some(hub_id) = hub_id {
            device.hub_id = hub_id.to_owned();
        }
        if !device.name.trim().is_empty() {
            device.pending = false;
        }
        self.bump_and_save()?;
        Ok(Outcome::Updated)
    }

    /// Deleting a device revokes its PSK: re-enrolling issues a new one (0030).
    pub fn delete_device(&mut self, id: &str) -> anyhow::Result<Outcome> {
        if self.state.devices.remove(id).is_none() {
            return Ok(Outcome::NotFound);
        }
        self.bump_and_save()?;
        Ok(Outcome::Updated)
    }

    pub fn heartbeat(
        &mut self,
        hub_id: &str,
        version: &str,
        device_ids: &[String],
    ) -> anyhow::Result<Outcome> {
        let Some(hub) = self.state.hubs.get_mut(hub_id) else {
            return Ok(Outcome::NotFound);
        };
        hub.last_seen = now_secs();
        hub.version = version.to_owned();
        // A hub only serves the devices the registry assigned to it; report drift, don't rewrite.
        for id in device_ids {
            if let Some(device) = self.state.devices.get(id)
                && device.hub_id != hub_id
            {
                tracing::warn!(
                    hub_id, device_id = id, assigned = %device.hub_id,
                    "hub reports a device that is assigned elsewhere"
                );
            }
        }
        self.save()?;
        Ok(Outcome::Updated)
    }

    /// Config the hub should apply, including the PSKs of its devices (0030 §2).
    pub fn hub_config(&self, hub_id: &str) -> serde_json::Value {
        let devices: Vec<serde_json::Value> = self
            .state
            .devices
            .values()
            .filter(|d| d.hub_id == hub_id)
            .map(|d| {
                serde_json::json!({
                    "id": d.id,
                    "name": d.name,
                    "room": d.room,
                    "psk": d.psk,
                    "pending": d.pending,
                })
            })
            .collect();
        serde_json::json!({
            "config_version": self.state.config_version,
            "hub_id": hub_id,
            "devices": devices,
        })
    }

    fn bump_and_save(&mut self) -> anyhow::Result<()> {
        self.state.config_version = self.state.config_version.saturating_add(1);
        self.save()
    }

    /// Write via temp file + rename so a power cut never leaves half a JSON file.
    fn save(&self) -> anyhow::Result<()> {
        let raw = serde_json::to_vec_pretty(&self.state)?;
        let tmp = self.path.with_extension("json.tmp");
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&tmp, &raw)
            .map_err(|e| anyhow::anyhow!("cannot write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &self.path)
            .map_err(|e| anyhow::anyhow!("cannot replace {}: {e}", self.path.display()))?;
        Ok(())
    }
}

/// `haro-` + 6 lowercase hex chars (§2).
pub fn is_device_id(id: &str) -> bool {
    match id.strip_prefix("haro-") {
        Some(rest) => {
            rest.len() == 6
                && rest
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> crate::config::RegistryConfig {
        crate::config::RegistryConfig {
            listen: "127.0.0.1:0".to_owned(),
            admin_key: "test-admin-key-1234".to_owned(),
            data: ":memory:".to_owned(),
            hubs: vec![
                crate::config::HubConfig {
                    id: "hub-a".to_owned(),
                    url: "ws://hub-a/device".to_owned(),
                    key: "key-a".to_owned(),
                    name: "A".to_owned(),
                },
                crate::config::HubConfig {
                    id: "hub-b".to_owned(),
                    url: "ws://hub-b/device".to_owned(),
                    key: "key-b".to_owned(),
                    name: "B".to_owned(),
                },
            ],
        }
    }

    fn store_in(dir: &std::path::Path) -> Store {
        let mut store = Store::open(dir.join("registry.json")).unwrap();
        store.sync_hubs(&config().hubs).unwrap();
        store
    }

    fn tempdir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "haro-registry-test-{name}-{}-{}",
            std::process::id(),
            now_secs()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn device_ids() {
        assert!(is_device_id("haro-a1b2c3"));
        assert!(!is_device_id("haro-A1B2C3"));
        assert!(!is_device_id("haro-a1b2c"));
        assert!(!is_device_id("esp32-a1b2c3"));
    }

    #[test]
    fn enroll_is_trust_on_first_use_only() {
        let dir = tempdir("enroll");
        let mut store = store_in(&dir);
        let (outcome, psk) = store.enroll("haro-a1b2c3", "0.1.0").unwrap();
        assert_eq!(outcome, Outcome::Enrolled);
        let psk = psk.unwrap();
        assert_eq!(psk.len(), 64);
        assert!(store.device("haro-a1b2c3").unwrap().pending);

        let (again, none) = store.enroll("haro-a1b2c3", "0.1.0").unwrap();
        assert_eq!(again, Outcome::AlreadyEnrolled);
        assert!(none.is_none());

        // Survives a reopen: the PSK is durable.
        let reopened = Store::open(dir.join("registry.json")).unwrap();
        assert_eq!(reopened.device("haro-a1b2c3").unwrap().psk, psk);
    }

    #[test]
    fn enroll_spreads_devices_over_hubs() {
        let dir = tempdir("spread");
        let mut store = store_in(&dir);
        let (_, _) = store.enroll("haro-000001", "").unwrap();
        let (_, _) = store.enroll("haro-000002", "").unwrap();
        let (_, _) = store.enroll("haro-000003", "").unwrap();
        let hubs: Vec<&str> = store
            .state()
            .devices
            .values()
            .map(|d| d.hub_id.as_str())
            .collect();
        assert_eq!(hubs.iter().filter(|h| **h == "hub-a").count(), 2);
        assert_eq!(hubs.iter().filter(|h| **h == "hub-b").count(), 1);
    }

    #[test]
    fn delete_revokes_and_allows_a_new_psk() {
        let dir = tempdir("delete");
        let mut store = store_in(&dir);
        let (_, first) = store.enroll("haro-a1b2c3", "").unwrap();
        store.delete_device("haro-a1b2c3").unwrap();
        let (outcome, second) = store.enroll("haro-a1b2c3", "").unwrap();
        assert_eq!(outcome, Outcome::Enrolled);
        assert_ne!(first, second);
    }

    #[test]
    fn version_changes_on_every_mutation() {
        let dir = tempdir("version");
        let mut store = store_in(&dir);
        let start = store.state().config_version;
        store.enroll("haro-a1b2c3", "").unwrap();
        let after_enroll = store.state().config_version;
        assert!(after_enroll > start);
        store
            .update_device("haro-a1b2c3", Some("Cocina"), None, None)
            .unwrap();
        assert!(store.state().config_version > after_enroll);
        let device = store.device("haro-a1b2c3").unwrap();
        assert!(!device.pending, "naming a device clears pending");
        assert_eq!(device.name, "Cocina");
    }

    #[test]
    fn hub_config_only_lists_its_own_devices() {
        let dir = tempdir("hubconfig");
        let mut store = store_in(&dir);
        store.enroll("haro-000001", "").unwrap();
        store.enroll("haro-000002", "").unwrap();
        let a = store.hub_config("hub-a");
        let devices = a["devices"].as_array().unwrap();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0]["id"], "haro-000001");
        assert!(devices[0]["psk"].as_str().unwrap().len() == 64);
    }
}
