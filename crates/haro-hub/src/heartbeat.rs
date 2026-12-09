//! Hub → registry heartbeat and config fetch (0030 §2, §4).
//!
//! The registry is the source of truth for which devices this hub serves and with which PSKs. The hub
//! keeps working if the registry is down: it just keeps the last config it applied.

use std::time::Duration;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use tokio::time::interval;

use crate::config::RegistryLink;
use crate::{DeviceConfig, Hub};

/// Header the registry expects; the value is the per-hub key (0030 §4).
const HUB_KEY_HEADER: &str = "x-haro-hub-key";

#[derive(Debug, Serialize)]
struct HeartbeatRequest {
    version: String,
    devices: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct HubConfigPayload {
    config_version: u64,
    #[serde(default)]
    hub_id: String,
    #[serde(default)]
    devices: Vec<DevicePayload>,
}

#[derive(Debug, Deserialize)]
struct DevicePayload {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    room: String,
    psk: String,
    #[serde(default)]
    pending: bool,
}

/// Start the heartbeat loop if the config has a registry. Returns `None` otherwise.
pub fn spawn(hub: Hub) -> Option<JoinHandle<()>> {
    let link = hub.registry().cloned()?;
    Some(tokio::spawn(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        let secs = link.heartbeat_secs.max(5);
        let mut tick = interval(Duration::from_secs(secs));
        tracing::info!(url = %link.url, every_secs = secs, "registry heartbeat started");
        loop {
            tick.tick().await;
            match beat(&client, &hub, &link).await {
                Ok(applied) => {
                    if applied {
                        tracing::info!("registry config applied");
                    }
                }
                Err(err) => tracing::warn!(error = %err, "registry heartbeat failed"),
            }
        }
    }))
}

async fn beat(client: &reqwest::Client, hub: &Hub, link: &RegistryLink) -> anyhow::Result<bool> {
    let url = format!(
        "{}/api/v1/hubs/{}/heartbeat",
        link.url.trim_end_matches('/'),
        hub.settings().id
    );
    let request = HeartbeatRequest {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        devices: hub.device_ids().await,
    };
    let response = client
        .post(&url)
        .header(HUB_KEY_HEADER, &link.key)
        .json(&request)
        .send()
        .await
        .with_context(|| format!("POST {url}"))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("registry answered {status}: {body}");
    }

    let payload: HubConfigPayload = response.json().await.context("bad hub config")?;
    if payload.hub_id != hub.settings().id {
        tracing::warn!(
            expected = %hub.settings().id,
            got = %payload.hub_id,
            "registry config for a different hub, ignoring"
        );
        return Ok(false);
    }

    let devices = payload
        .devices
        .into_iter()
        .map(|device| DeviceConfig {
            id: device.id,
            psk: device.psk,
            name: device.name,
            room: device.room,
            pending: device.pending,
        })
        .collect();

    Ok(hub.apply_config(payload.config_version, devices).await)
}
