//! One device session: handshake (§3), then audio (§4) and events (§5).

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use haro_proto::audio::{self, AudioFrame, AudioHeader};
use haro_proto::events::{
    AudioConfig, AudioFormat, Challenge, ErrorEvent, LedPattern, MicState, Play, Ready, StreamKind,
    close,
};
use haro_proto::{self as proto, DeviceEvent, HubEvent};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::Hub;
use crate::record::Recorder;

type Sink = SplitSink<WebSocket, Message>;
type Source = SplitStream<WebSocket>;
type HmacSha256 = Hmac<Sha256>;

const PROTO: u32 = proto::PROTO_VERSION;
static NEXT_STREAM: AtomicU64 = AtomicU64::new(1);

fn new_stream_id() -> u8 {
    NEXT_STREAM.fetch_add(1, Ordering::Relaxed) as u8
}

/// Run one device connection to completion. Errors here are transport-level; protocol failures are
/// answered with an `error` event plus a close code (§6).
pub async fn run(hub: Hub, socket: WebSocket, peer: SocketAddr) -> anyhow::Result<()> {
    let (mut tx, mut rx) = socket.split();

    // §3 step 1: a fresh nonce for every connection.
    let nonce = hex::encode(rand::random::<[u8; 16]>());
    send_json(
        &mut tx,
        &HubEvent::Challenge(Challenge {
            proto: PROTO,
            hub_id: hub.settings().id.clone(),
            nonce: nonce.clone(),
        }),
    )
    .await?;

    // §3 step 2: the device authenticates.
    let auth = match tokio::time::timeout(proto::HANDSHAKE_TIMEOUT, next_event(&mut rx)).await {
        Err(_) => {
            return fail(&mut tx, "handshake_timeout", close::HANDSHAKE_TIMEOUT).await;
        }
        Ok(Err(err)) => return Err(err),
        Ok(Ok(DeviceEvent::Auth(auth))) => auth,
        Ok(Ok(other)) => {
            tracing::warn!(%peer, event = ?other, "expected auth, got another event");
            return fail(&mut tx, "auth_required", close::AUTH_FAILED).await;
        }
    };

    if auth.proto != PROTO {
        return fail(&mut tx, "unsupported_proto", close::UNSUPPORTED_PROTO).await;
    }
    let Some(device) = hub.device(&auth.device_id).await else {
        tracing::info!(%peer, device_id = %auth.device_id, "unknown device");
        return fail(&mut tx, "unknown_device", close::UNKNOWN_DEVICE).await;
    };
    if auth.nonce != nonce {
        tracing::warn!(device_id = %auth.device_id, "stale or forged nonce");
        return fail(&mut tx, "auth_failed", close::AUTH_FAILED).await;
    }
    let psk = device.psk_bytes()?;
    if !verify_hmac(&psk, &nonce, &auth.device_id, &auth.mac) {
        tracing::warn!(device_id = %auth.device_id, "bad hmac");
        return fail(&mut tx, "auth_failed", close::AUTH_FAILED).await;
    }

    let up = match auth.audio.clone() {
        Some(format) if supported(&format) => format,
        Some(_) => return fail(&mut tx, "unsupported_audio", close::UNSUPPORTED_PROTO).await,
        None => AudioFormat::pcm16_mono_16k(),
    };
    let down = AudioFormat {
        sample_rate: up.sample_rate,
        channels: 1,
        format: "pcm_s16le".to_owned(),
        frame_ms: up.frame_ms.max(10),
    };
    let session = hex::encode(rand::random::<[u8; 4]>());

    // §3 step 3. The hub is the source of truth for state (§5).
    send_json(
        &mut tx,
        &HubEvent::Ready(Ready {
            proto: PROTO,
            session: session.clone(),
            hub_id: hub.settings().id.clone(),
            name: device.name.clone(),
            room: device.room.clone(),
            audio: AudioConfig {
                up: up.clone(),
                down: down.clone(),
            },
            mic: MicState::On,
            led: LedPattern::Idle,
            volume: 70,
        }),
    )
    .await?;

    tracing::info!(
        %peer, device_id = %device.id, session = %session, fw = %auth.fw,
        sample_rate = down.sample_rate, "device ready"
    );

    hub.attach_session(crate::SessionInfo {
        device_id: device.id.clone(),
        session: session.clone(),
        peer,
        connected_at: Instant::now(),
        frames_in: 0,
        frames_out: 0,
    })
    .await;

    let mut recorder = match hub.settings().record_dir.as_deref() {
        Some(dir) => match Recorder::create(dir, &device.id, &session, up.sample_rate) {
            Ok(recorder) => {
                tracing::info!(path = %recorder.path().display(), "recording microphone");
                Some(recorder)
            }
            Err(err) => {
                tracing::warn!(error = %err, "cannot record this session");
                None
            }
        },
        None => None,
    };

    let result = pump(
        &hub,
        &mut tx,
        &mut rx,
        &device.id,
        &session,
        &down,
        &mut recorder,
    )
    .await;

    if let Some(recorder) = recorder {
        match recorder.finish() {
            Ok((path, frames)) => tracing::info!(path = %path.display(), frames, "recording saved"),
            Err(err) => tracing::warn!(error = %err, "cannot finish recording"),
        }
    }

    hub.detach_session(&device.id).await;
    tracing::info!(device_id = %device.id, session = %session, "session closed");
    result
}

/// The steady-state loop: audio in, audio out, events, keepalive.
async fn pump(
    hub: &Hub,
    tx: &mut Sink,
    rx: &mut Source,
    device_id: &str,
    session: &str,
    down: &AudioFormat,
    recorder: &mut Option<Recorder>,
) -> anyhow::Result<()> {
    let mut ping = tokio::time::interval(Duration::from_secs(hub.settings().ping_secs.max(1)));
    ping.tick().await; // the first tick is immediate
    let mut stream = Loopback::default();

    loop {
        tokio::select! {
            _ = ping.tick() => {
                if tx.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            message = rx.next() => {
                let Some(message) = message else { break };
                let message = match message {
                    Ok(message) => message,
                    Err(err) => {
                        tracing::debug!(device_id = %device_id, error = %err, "websocket error");
                        break;
                    }
                };
                match message {
                    Message::Binary(bytes) => {
                        hub.count_frames(device_id, true).await;
                        if let Err(err) =
                            on_audio(hub, tx, &mut stream, &bytes, device_id, down, recorder).await
                        {
                            tracing::debug!(device_id = %device_id, error = %err, "bad audio frame");
                        }
                    }
                    Message::Text(text) => on_event(hub, tx, device_id, text.as_str()).await?,
                    Message::Close(frame) => {
                        tracing::debug!(device_id = %device_id, ?frame, "device closed");
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    if stream.active {
        tracing::debug!(device_id = %device_id, session = %session, "device left mid-stream");
    }
    Ok(())
}

#[derive(Default)]
struct Loopback {
    active: bool,
    stream_id: u8,
    seq: u32,
}

async fn on_audio(
    hub: &Hub,
    tx: &mut Sink,
    stream: &mut Loopback,
    bytes: &[u8],
    device_id: &str,
    down: &AudioFormat,
    recorder: &mut Option<Recorder>,
) -> anyhow::Result<()> {
    let frame = AudioFrame::decode(bytes)?;

    let mut recording_failed = false;
    if let Some(active) = recorder.as_mut() {
        if let Err(err) = active.write_pcm(frame.payload) {
            tracing::warn!(error = %err, "recording failed, stopping it");
            recording_failed = true;
        }
    }
    if recording_failed {
        *recorder = None;
    }

    if !hub.settings().loopback {
        return Ok(());
    }

    // A new logical playback stream starts when the previous one ended (§4 FINAL).
    let start = !stream.active;
    if start {
        stream.active = true;
        stream.stream_id = new_stream_id();
        stream.seq = 0;
        send_json(
            tx,
            &HubEvent::Play(Play {
                stream_id: stream.stream_id,
                kind: if frame.header.flags.is_music() {
                    StreamKind::Music
                } else {
                    StreamKind::Speech
                },
                rate: (down.sample_rate != proto::SAMPLE_RATE).then_some(down.sample_rate),
            }),
        )
        .await?;
    }

    let mut flags = frame.header.flags;
    flags = flags
        .without(audio::flags::DISCONTINUITY)
        .with(if flags.is_music() {
            audio::flags::MUSIC
        } else {
            audio::flags::SPEECH
        });
    if start {
        flags = flags.with(audio::flags::DISCONTINUITY);
    }
    let last = frame.header.flags.is_final();
    if last {
        flags = flags.with(audio::flags::FINAL);
    }

    let header = AudioHeader::new(flags, stream.stream_id, stream.seq, frame.header.timestamp);
    stream.seq = stream.seq.wrapping_add(1);
    let out = AudioFrame::new(header, frame.payload).encode();
    tx.send(Message::Binary(out.into())).await?;
    hub.count_frames(device_id, false).await;

    if last {
        stream.active = false;
    }
    Ok(())
}

async fn on_event(_hub: &Hub, tx: &mut Sink, device_id: &str, raw: &str) -> anyhow::Result<()> {
    if raw.len() > proto::MAX_EVENT_BYTES {
        tracing::warn!(device_id = %device_id, len = raw.len(), "event too big");
        return Ok(());
    }
    let event: DeviceEvent = match serde_json::from_str(raw) {
        Ok(event) => event,
        Err(err) => {
            tracing::warn!(device_id = %device_id, error = %err, raw, "unparsable event");
            return Ok(());
        }
    };

    match event {
        DeviceEvent::State(state) => {
            tracing::debug!(
                device_id = %device_id, mic = ?state.mic, playing = state.playing,
                underruns = state.underruns, mic_drop = state.mic_drop, rssi = ?state.rssi,
                "device state"
            );
        }
        DeviceEvent::Button(button) => {
            tracing::info!(
                device_id = %device_id, button = %button.id, action = ?button.action,
                "button"
            );
            // A press while the hub talks is a barge-in: flush whatever is buffered (§5).
            if matches!(button.action, haro_proto::ButtonAction::Press) {
                send_json(tx, &HubEvent::Flush(haro_proto::Flush { stream_id: None })).await?;
            }
        }
        DeviceEvent::Volume(volume) => {
            tracing::info!(device_id = %device_id, ?volume, "volume");
        }
        DeviceEvent::Error(error) => {
            tracing::warn!(device_id = %device_id, code = %error.code, msg = ?error.msg, "device error");
        }
        DeviceEvent::Auth(_) => {
            tracing::warn!(device_id = %device_id, "auth after handshake, ignoring");
        }
    }
    Ok(())
}

fn supported(format: &AudioFormat) -> bool {
    format.format.eq_ignore_ascii_case("pcm_s16le")
        && format.channels == 1
        && matches!(format.sample_rate, 16_000 | 24_000)
        && (10..=60).contains(&format.frame_ms)
}

fn verify_hmac(psk: &[u8], nonce: &str, device_id: &str, mac_hex: &str) -> bool {
    let Ok(expected) = hex::decode(mac_hex) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(psk) else {
        return false;
    };
    mac.update(nonce.as_bytes());
    mac.update(device_id.as_bytes());
    mac.verify_slice(&expected).is_ok()
}

async fn next_event(rx: &mut Source) -> anyhow::Result<DeviceEvent> {
    while let Some(message) = rx.next().await {
        match message? {
            Message::Text(text) => {
                if text.len() > proto::MAX_EVENT_BYTES {
                    anyhow::bail!("event too big");
                }
                return Ok(serde_json::from_str(text.as_str())?);
            }
            Message::Binary(_) => anyhow::bail!("audio before handshake"),
            Message::Close(_) => anyhow::bail!("closed during handshake"),
            _ => {}
        }
    }
    anyhow::bail!("closed during handshake")
}

async fn send_json(tx: &mut Sink, event: &HubEvent) -> anyhow::Result<()> {
    let text = serde_json::to_string(event)?;
    tx.send(Message::Text(text.into())).await?;
    Ok(())
}

/// Send `error` then close with the matching code (§6).
async fn fail(tx: &mut Sink, code: &str, close_code: u16) -> anyhow::Result<()> {
    let event = HubEvent::Error(ErrorEvent {
        code: code.to_owned(),
        msg: None,
    });
    let _ = send_json(tx, &event).await;
    let _ = tx
        .send(Message::Close(Some(CloseFrame {
            code: close_code,
            reason: Utf8Bytes::from_static(""),
        })))
        .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_the_c_spec() {
        // HMAC-SHA256(psk, nonce || device_id), lowercase hex.
        let psk = [0x42u8; 32];
        let nonce = "0123456789abcdef0123456789abcdef";
        let device_id = "haro-a1b2c3";
        let mut mac = HmacSha256::new_from_slice(&psk).unwrap();
        mac.update(nonce.as_bytes());
        mac.update(device_id.as_bytes());
        let hex_mac = hex::encode(mac.finalize().into_bytes());
        assert_eq!(hex_mac.len(), 64);
        assert!(verify_hmac(&psk, nonce, device_id, &hex_mac));
        assert!(!verify_hmac(&psk, nonce, "haro-000000", &hex_mac));
        assert!(!verify_hmac(&psk, nonce, device_id, "zz"));
    }

    #[test]
    fn accepts_only_v1_formats() {
        assert!(supported(&AudioFormat::pcm16_mono_16k()));
        let stereo = AudioFormat {
            channels: 2,
            ..AudioFormat::pcm16_mono_16k()
        };
        assert!(!supported(&stereo));
        let odd_rate = AudioFormat {
            sample_rate: 22_050,
            ..AudioFormat::pcm16_mono_16k()
        };
        assert!(!supported(&odd_rate));
    }
}
