//! Three services, one test: a real registry, a real hub and the fake device.
//!
//! The hub starts with an empty device list, learns the device (and its PSK) from the registry
//! heartbeat, and only then can the device authenticate (0030 §2, 0031).

use std::time::Duration;

use haro_hub::{Config, Hub, HubSettings, RegistryLink};
use haro_registry::Registry;
use haro_registry::config::{HubConfig, RegistryConfig};

const DEVICE_ID: &str = "haro-a1b2c3";
const HUB_KEY: &str = "hub-key-for-tests";

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("haro-hub-registry-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn hub_learns_its_devices_from_the_registry() {
    // 1. Registry, with one hub registered but no devices yet.
    let dir = temp_dir("learn");
    let registry = Registry::new(RegistryConfig {
        listen: "127.0.0.1:0".to_owned(),
        admin_key: "admin-key-for-tests".to_owned(),
        data: dir.join("registry.json").display().to_string(),
        hubs: vec![HubConfig {
            id: "hub-test".to_owned(),
            // Not used by this test: the device dials the hub directly.
            url: "ws://127.0.0.1:9/device".to_owned(),
            key: HUB_KEY.to_owned(),
            name: "Test".to_owned(),
        }],
    })
    .expect("registry");
    let listener = registry.bind("127.0.0.1:0").await.expect("bind registry");
    let registry_addr = listener.local_addr().expect("addr");
    let serving = registry.clone();
    tokio::spawn(async move {
        let _ = serving.serve(listener).await;
    });

    // 2. A device enrolls (trust on first use) and gets its PSK.
    let enroll = reqwest::Client::new()
        .post(format!("http://{registry_addr}/api/v1/enroll"))
        .json(&serde_json::json!({ "device_id": DEVICE_ID, "fw": "0.1.0" }))
        .send()
        .await
        .expect("enroll");
    assert!(enroll.status().is_success());
    let enrolled: serde_json::Value = enroll.json().await.expect("json");
    let psk = enrolled["psk"].as_str().expect("psk").to_owned();

    // 3. The hub starts empty and only knows where the registry is.
    let hub = Hub::new(Config {
        hub: HubSettings {
            id: "hub-test".to_owned(),
            listen: "127.0.0.1:0".to_owned(),
            loopback: true,
            ping_secs: 10,
            record_dir: None,
        },
        devices: Vec::new(),
        registry: Some(RegistryLink {
            url: format!("http://{registry_addr}"),
            key: HUB_KEY.to_owned(),
            heartbeat_secs: 5,
        }),
    })
    .expect("hub");
    let hub_listener = hub.bind("127.0.0.1:0").await.expect("bind hub");
    let hub_addr = hub_listener.local_addr().expect("hub addr");
    let serving = hub.clone();
    tokio::spawn(async move {
        let _ = serving.serve(hub_listener).await;
    });
    let _beat = haro_hub::heartbeat::spawn(hub.clone());

    // 4. The heartbeat brings the device in, PSK included.
    let mut learned = false;
    for _ in 0..50 {
        if hub.device(DEVICE_ID).await.is_some() {
            learned = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(learned, "hub did not learn the device from the registry");
    assert!(hub.config_version() >= 1);
    let device = hub.device(DEVICE_ID).await.expect("device");
    assert_eq!(device.psk, psk);
    assert!(device.pending, "the panel has not named it yet");

    // 5. The device can now authenticate against that PSK.
    let mut options = fake_device::Options::new(
        format!("ws://{hub_addr}/device"),
        DEVICE_ID,
        &hex::decode(&psk).unwrap(),
    );
    options.seconds = 0.3;
    let report = fake_device::run(options).await.expect("session");
    assert_eq!(report.hub_id, "hub-test");
    assert!(report.frames_received > 0);
}

#[tokio::test]
async fn a_device_the_registry_dropped_is_refused() {
    let dir = temp_dir("dropped");
    let registry = Registry::new(RegistryConfig {
        listen: "127.0.0.1:0".to_owned(),
        admin_key: "admin-key-for-tests".to_owned(),
        data: dir.join("registry.json").display().to_string(),
        hubs: vec![HubConfig {
            id: "hub-test".to_owned(),
            url: "ws://127.0.0.1:9/device".to_owned(),
            key: HUB_KEY.to_owned(),
            name: "Test".to_owned(),
        }],
    })
    .expect("registry");
    let listener = registry.bind("127.0.0.1:0").await.expect("bind registry");
    let registry_addr = listener.local_addr().expect("addr");
    let serving = registry.clone();
    tokio::spawn(async move {
        let _ = serving.serve(listener).await;
    });

    let enroll = reqwest::Client::new()
        .post(format!("http://{registry_addr}/api/v1/enroll"))
        .json(&serde_json::json!({ "device_id": DEVICE_ID }))
        .send()
        .await
        .expect("enroll");
    let psk: serde_json::Value = enroll.json().await.expect("json");
    let psk = psk["psk"].as_str().expect("psk").to_owned();

    let hub = Hub::new(Config {
        hub: HubSettings {
            id: "hub-test".to_owned(),
            listen: "127.0.0.1:0".to_owned(),
            loopback: true,
            ping_secs: 10,
            record_dir: None,
        },
        devices: Vec::new(),
        registry: Some(RegistryLink {
            url: format!("http://{registry_addr}"),
            key: HUB_KEY.to_owned(),
            heartbeat_secs: 5,
        }),
    })
    .expect("hub");
    let hub_listener = hub.bind("127.0.0.1:0").await.expect("bind hub");
    let hub_addr = hub_listener.local_addr().expect("hub addr");
    let serving = hub.clone();
    tokio::spawn(async move {
        let _ = serving.serve(hub_listener).await;
    });
    let _beat = haro_hub::heartbeat::spawn(hub.clone());

    for _ in 0..50 {
        if hub.device(DEVICE_ID).await.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(hub.device(DEVICE_ID).await.is_some());

    // Simulate the panel deleting the device: the next heartbeat removes it from the hub.
    registry.delete_device(DEVICE_ID).await.expect("delete");
    let mut removed = false;
    for _ in 0..50 {
        if hub.device(DEVICE_ID).await.is_none() {
            removed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(removed, "hub kept a device the registry dropped");

    let mut options = fake_device::Options::new(
        format!("ws://{hub_addr}/device"),
        DEVICE_ID,
        &hex::decode(&psk).unwrap(),
    );
    options.seconds = 0.2;
    let err = fake_device::run(options)
        .await
        .expect_err("must be refused");
    assert!(format!("{err:#}").contains("unknown_device"), "{err:#}");
}
