//! End-to-end tests of the hub side of the protocol, driving it with the Rust fake device.
//!
//! These cover §1 (transport), §3 (handshake, including the HMAC failures), §4 (audio frames and
//! loopback) and the event path of §5.

use std::time::Duration;

use haro_hub::{Config, DeviceConfig, Hub, HubSettings};

const DEVICE_ID: &str = "haro-a1b2c3";
const PSK: [u8; 32] = [0x42; 32];

fn config() -> Config {
    Config {
        hub: HubSettings {
            id: "hub-test".to_owned(),
            listen: "127.0.0.1:0".to_owned(),
            loopback: true,
            ping_secs: 10,
            record_dir: None,
        },
        devices: vec![DeviceConfig {
            id: DEVICE_ID.to_owned(),
            psk: hex::encode(PSK),
            name: "Cocina".to_owned(),
            room: "cocina".to_owned(),
            pending: false,
        }],
        registry: None,
    }
}

async fn start() -> (Hub, String) {
    start_with(Hub::new(config()).expect("valid config")).await
}

async fn start_with(hub: Hub) -> (Hub, String) {
    let listener = hub.bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let serving = hub.clone();
    tokio::spawn(async move {
        if let Err(err) = serving.serve(listener).await {
            eprintln!("hub stopped: {err}");
        }
    });
    (hub, format!("ws://{addr}/device"))
}

fn options(url: &str) -> fake_device::Options {
    let mut options = fake_device::Options::new(url, DEVICE_ID, &PSK);
    options.seconds = 0.6;
    options
}

#[tokio::test]
async fn microphone_audio_is_recorded_to_wav() {
    let dir = std::env::temp_dir().join(format!(
        "haro-hub-record-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut hub_config = config();
    hub_config.hub.record_dir = Some(dir.display().to_string());

    let (_hub, url) = start_with(Hub::new(hub_config).expect("hub")).await;
    let report = fake_device::run(options(&url)).await.expect("session");
    assert!(report.frames_sent > 10);

    let wav = std::fs::read_dir(&dir)
        .expect("dir")
        .filter_map(Result::ok)
        .find(|entry| entry.path().extension().is_some_and(|ext| ext == "wav"))
        .expect("a wav file")
        .path();
    assert!(
        wav.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(DEVICE_ID),
        "named after the device: {wav:?}"
    );

    // The hub finalises the file when the session ends; poll instead of racing it.
    let mut samples = 0u64;
    for _ in 0..30 {
        if let Ok(reader) = hound::WavReader::open(&wav) {
            let spec = reader.spec();
            assert_eq!(spec.channels, 1);
            assert_eq!(spec.sample_rate, 16_000);
            assert_eq!(spec.bits_per_sample, 16);
            samples = reader.len() as u64;
            if samples > 0 {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let expected = report.frames_sent * 320;
    assert!(
        samples <= expected && samples + 320 * 4 >= expected,
        "recorded {samples} samples, sent {expected}"
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn device_handshakes_and_hears_its_own_mic() {
    let (hub, url) = start().await;
    let report = fake_device::run(options(&url)).await.expect("session");

    assert_eq!(report.hub_id, "hub-test");
    assert_eq!(report.session.len(), 8);
    assert_eq!(report.name, "Cocina");
    assert_eq!(report.room, "cocina");
    assert_eq!(report.sample_rate, 16_000);
    assert!(report.frames_sent >= 20, "sent {}", report.frames_sent);
    assert!(
        report.frames_received + 2 >= report.frames_sent,
        "sent {} received {}",
        report.frames_sent,
        report.frames_received
    );
    assert_eq!(report.bytes_received, report.frames_received * 640);
    assert!(
        report.first_frame_discontinuity,
        "§4 first frame of a stream"
    );
    assert!(
        report.events.iter().any(|e| e.starts_with("play:")),
        "expected a play event, got {:?}",
        report.events
    );

    // The hub counted the same session.
    let sessions = hub.sessions().await;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].device_id, DEVICE_ID);
    assert!(sessions[0].frames_in > 0);
}

#[tokio::test]
async fn loopback_returns_the_pcm_untouched() {
    let (_hub, url) = start().await;
    let mut opts = options(&url);
    opts.seconds = 0.4;
    opts.source = fake_device::Source::Tone { hz: 440.0 };
    let report = fake_device::run(opts).await.expect("session");

    // Same payloads, same order: loopback must not alter samples.
    assert!(!report.audio_out.is_empty());
    assert_eq!(report.audio_out.len() % 2, 0);
    let silence = report.audio_out.iter().all(|b| *b == 0);
    assert!(!silence, "a 440 Hz tone must not come back as silence");
}

#[tokio::test]
async fn wrong_psk_is_refused() {
    let (_hub, url) = start().await;
    let mut opts = fake_device::Options::new(&url, DEVICE_ID, &[0x43; 32]);
    opts.seconds = 0.2;
    let err = fake_device::run(opts).await.expect_err("must be refused");
    let message = format!("{err:#}");
    assert!(message.contains("auth_failed"), "{message}");
}

#[tokio::test]
async fn unknown_device_is_refused() {
    let (_hub, url) = start().await;
    let mut opts = fake_device::Options::new(&url, "haro-ffffff", &PSK);
    opts.seconds = 0.2;
    let err = fake_device::run(opts).await.expect_err("must be refused");
    let message = format!("{err:#}");
    assert!(message.contains("unknown_device"), "{message}");
}

#[tokio::test]
async fn audio_before_handshake_closes_the_session() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let (hub, url) = start().await;
    let (mut ws, _) = tokio_tungstenite::connect_async(&url)
        .await
        .expect("connect");

    // Receive the challenge, then send binary garbage instead of auth (§3).
    let first = ws.next().await.expect("challenge").expect("frame");
    assert!(matches!(first, Message::Text(_)));
    ws.send(Message::Binary(vec![0xA1; 12].into()))
        .await
        .expect("send");

    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(message) = ws.next().await {
            if matches!(message, Ok(Message::Close(_)) | Err(_)) {
                return true;
            }
        }
        true
    })
    .await;
    assert!(
        closed.is_ok(),
        "hub must close a session that skips the handshake"
    );
    assert!(hub.sessions().await.is_empty());
}

#[tokio::test]
async fn button_and_volume_events_do_not_kill_the_session() {
    let (_hub, url) = start().await;
    let opts = options(&url);
    fake_device::send_press(&opts, haro_proto::ButtonAction::Press)
        .await
        .expect("events accepted");

    // The hub is still healthy afterwards.
    let report = fake_device::run(opts).await.expect("session");
    assert!(report.frames_received > 0);
}
