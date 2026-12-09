//! A Rust stand-in for the ESP32 firmware.
//!
//! It speaks the device side of `docs/protocol/device.md`: `challenge` → `auth` (HMAC-SHA256) →
//! `ready`, then streams PCM16 up and records what comes down. Used by the hub's integration tests
//! and by hand while the firmware does not exist yet.

use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use futures_util::{SinkExt, StreamExt};
use haro_proto::audio::{AudioFrame, AudioHeader, Flags, frame_bytes};
use haro_proto::events::{Auth, ButtonAction, ButtonEvent, DeviceEvent, HubEvent, MicState};
use haro_proto::{AudioFormat, DeviceVolume, StateEvent};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use tokio::time::interval;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type HmacSha256 = Hmac<Sha256>;
type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// Where the fake microphone audio comes from.
#[derive(Debug, Clone)]
pub enum Source {
    /// A sine tone at `hz`, 16 kHz mono PCM16.
    Tone { hz: f32 },
    /// A WAV file (mono or the left channel of a stereo file), resampled to 16 kHz.
    Wav { path: String },
    /// Digital silence: enough to exercise framing without carrying interesting audio.
    Silence,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub url: String,
    pub device_id: String,
    pub psk: Vec<u8>,
    pub source: Source,
    /// How long to stream microphone audio.
    pub seconds: f32,
    /// Send `state` every 10 s like the real device (§5). Off in short tests.
    pub send_state: bool,
}

impl Options {
    pub fn new(url: impl Into<String>, device_id: impl Into<String>, psk: &[u8]) -> Self {
        Self {
            url: url.into(),
            device_id: device_id.into(),
            psk: psk.to_vec(),
            source: Source::Tone { hz: 440.0 },
            seconds: 1.0,
            send_state: false,
        }
    }
}

/// What the fake device saw. Enough for tests to assert on the handshake and on loopback.
#[derive(Debug, Default)]
pub struct Report {
    pub hub_id: String,
    pub session: String,
    pub name: String,
    pub room: String,
    pub sample_rate: u32,
    pub frames_sent: u64,
    pub frames_received: u64,
    pub bytes_received: u64,
    /// Payloads of the playback stream, capped at `MAX_RECORDED` bytes.
    pub audio_out: Vec<u8>,
    /// Every `play`/`flush`/`led`/`error` event seen, in order, as `type` + detail.
    pub events: Vec<String>,
    pub first_frame_discontinuity: bool,
    pub mic_off_seen: bool,
    pub error_code: Option<String>,
}

pub const MAX_RECORDED: usize = 64 * 1024;

pub async fn run(options: Options) -> anyhow::Result<Report> {
    let (mut ws, _response) = tokio_tungstenite::connect_async(&options.url)
        .await
        .with_context(|| format!("cannot connect to {}", options.url))?;

    let mut report = Report::default();

    // §3 step 1.
    let challenge = match next_hub_event(&mut ws).await? {
        HubEvent::Challenge(challenge) => challenge,
        other => bail!("expected challenge, got {other:?}"),
    };

    // §3 step 2.
    let mac = hmac_hex(&options.psk, &challenge.nonce, &options.device_id);
    let audio = AudioFormat::pcm16_mono_16k();
    let auth = DeviceEvent::Auth(Auth {
        proto: challenge.proto,
        device_id: options.device_id.clone(),
        fw: "fake-0.1.0".to_owned(),
        nonce: challenge.nonce.clone(),
        mac,
        caps: ["mic", "spk", "btn", "led", "vol"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        audio: Some(audio.clone()),
    });
    send_event(&mut ws, &auth).await?;

    // §3 step 3.
    let ready = match next_hub_event(&mut ws).await? {
        HubEvent::Ready(ready) => ready,
        HubEvent::Error(err) => {
            report.error_code = Some(err.code.clone());
            bail!("hub refused the device: {} {:?}", err.code, err.msg);
        }
        other => bail!("expected ready, got {other:?}"),
    };

    report.hub_id = ready.hub_id.clone();
    report.session = ready.session.clone();
    report.name = ready.name.clone();
    report.room = ready.room.clone();
    report.sample_rate = ready.audio.down.sample_rate;
    report.mic_off_seen = ready.mic == MicState::Off;

    let frame_ms = ready.audio.up.frame_ms.max(1);
    let samples = frame_bytes(ready.audio.up.sample_rate, 1, frame_ms) / 2;
    let mut source = source_iter(&options.source, ready.audio.up.sample_rate);

    let deadline = Instant::now() + Duration::from_secs_f32(options.seconds.max(0.1));
    let mut tick = interval(Duration::from_millis(frame_ms as u64));
    tick.tick().await;
    let mut seq: u32 = 0;
    let mut timestamp: u32 = 0;
    let stream_id: u8 = 7;
    let mut sending = true;
    let mut last_state = Instant::now();
    let mut final_sent = false;

    while Instant::now() < deadline {
        tokio::select! {
            _ = tick.tick() => {
                if !sending {
                    continue;
                }
                let payload = source.next_payload(samples);
                let header = AudioHeader::new(Flags::empty().with(haro_proto::audio::flags::SPEECH), stream_id, seq, timestamp);
                let frame = AudioFrame::new(header, &payload);
                ws.send(Message::Binary(frame.encode().into())).await?;
                seq = seq.wrapping_add(1);
                timestamp = timestamp.wrapping_add(frame_ms);
                report.frames_sent += 1;

                if options.send_state && last_state.elapsed() >= Duration::from_secs(10) {
                    last_state = Instant::now();
                    send_event(&mut ws, &DeviceEvent::State(StateEvent {
                        mic: MicState::On,
                        playing: false,
                        underruns: 0,
                        mic_drop: 0,
                        rssi: Some(-60),
                        heap: Some(120_000),
                    })).await?;
                }
            }
            message = ws.next() => {
                let Some(message) = message else { break };
                match message? {
                    Message::Text(text) => {
                        let event: HubEvent = serde_json::from_str(text.as_str())?;
                        match event {
                            HubEvent::Mic(mic) => {
                                sending = mic.state == MicState::On;
                                if !sending {
                                    report.mic_off_seen = true;
                                }
                            }
                            HubEvent::Error(err) => {
                                report.error_code = Some(err.code.clone());
                                report.events.push(format!("error:{}", err.code));
                                break;
                            }
                            HubEvent::Flush(flush) => {
                                report.events.push(format!("flush:{:?}", flush.stream_id));
                            }
                            HubEvent::Play(play) => {
                                report.events.push(format!("play:{}:{:?}", play.stream_id, play.kind));
                            }
                            HubEvent::Led(led) => {
                                report.events.push(format!("led:{:?}", led.pattern));
                            }
                            HubEvent::Volume(volume) => {
                                report.events.push(format!("volume:{}", volume.level));
                            }
                            other => {
                                report.events.push(format!("{other:?}"));
                            }
                        }
                    }
                    Message::Binary(bytes) => {
                        let frame = AudioFrame::decode(&bytes)?;
                        if report.frames_received == 0 && frame.header.flags.is_discontinuity() {
                            report.first_frame_discontinuity = true;
                        }
                        report.frames_received += 1;
                        report.bytes_received += frame.payload.len() as u64;
                        if report.audio_out.len() < MAX_RECORDED {
                            let room = MAX_RECORDED - report.audio_out.len();
                            report.audio_out.extend_from_slice(&frame.payload[..frame.payload.len().min(room)]);
                        }
                    }
                    Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
                    Message::Close(frame) => {
                        report.events.push(format!("close:{:?}", frame.map(|f| f.code)));
                        break;
                    }
                }
            }
        }
    }

    // Send the last frame with FINAL so the hub closes the stream (§4), then drain briefly.
    if sending && !final_sent {
        let payload = source.next_payload(samples);
        let header = AudioHeader::new(
            Flags::empty()
                .with(haro_proto::audio::flags::SPEECH)
                .with(haro_proto::audio::flags::FINAL),
            stream_id,
            seq,
            timestamp,
        );
        ws.send(Message::Binary(
            AudioFrame::new(header, &payload).encode().into(),
        ))
        .await?;
        report.frames_sent += 1;
        final_sent = true;
    }
    let _ = final_sent;

    let drain = async {
        while let Some(message) = ws.next().await {
            match message {
                Ok(Message::Text(text)) => {
                    if let Ok(HubEvent::Play(play)) =
                        serde_json::from_str::<HubEvent>(text.as_str())
                    {
                        report
                            .events
                            .push(format!("play:{}:{:?}", play.stream_id, play.kind));
                    }
                }
                Ok(Message::Binary(bytes)) => {
                    if let Ok(frame) = AudioFrame::decode(&bytes) {
                        report.frames_received += 1;
                        report.bytes_received += frame.payload.len() as u64;
                        if report.audio_out.len() < MAX_RECORDED {
                            let room = MAX_RECORDED - report.audio_out.len();
                            report
                                .audio_out
                                .extend_from_slice(&frame.payload[..frame.payload.len().min(room)]);
                        }
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_millis(500), drain).await;

    let _ = ws.close(None).await;
    Ok(report)
}

/// Send the events a user would cause, to exercise §5 in tests and by hand.
pub async fn send_press(options: &Options, action: ButtonAction) -> anyhow::Result<()> {
    let (mut ws, _) = tokio_tungstenite::connect_async(&options.url).await?;
    let challenge = match next_hub_event(&mut ws).await? {
        HubEvent::Challenge(challenge) => challenge,
        other => bail!("expected challenge, got {other:?}"),
    };
    let mac = hmac_hex(&options.psk, &challenge.nonce, &options.device_id);
    send_event(
        &mut ws,
        &DeviceEvent::Auth(Auth {
            proto: challenge.proto,
            device_id: options.device_id.clone(),
            fw: "fake-0.1.0".to_owned(),
            nonce: challenge.nonce,
            mac,
            caps: Vec::new(),
            audio: None,
        }),
    )
    .await?;
    let _ = next_hub_event(&mut ws).await?;
    send_event(
        &mut ws,
        &DeviceEvent::Button(ButtonEvent {
            id: "main".to_owned(),
            action,
        }),
    )
    .await?;
    send_event(
        &mut ws,
        &DeviceEvent::Volume(DeviceVolume {
            level: Some(55),
            delta: None,
        }),
    )
    .await?;
    let _ = ws.close(None).await;
    Ok(())
}

fn hmac_hex(psk: &[u8], nonce: &str, device_id: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(psk).expect("hmac accepts any key length");
    mac.update(nonce.as_bytes());
    mac.update(device_id.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

async fn next_hub_event(ws: &mut Ws) -> anyhow::Result<HubEvent> {
    while let Some(message) = ws.next().await {
        match message? {
            Message::Text(text) => return Ok(serde_json::from_str(text.as_str())?),
            Message::Binary(_) => bail!("audio before ready"),
            Message::Close(_) => bail!("closed during handshake"),
            _ => {}
        }
    }
    bail!("closed during handshake")
}

async fn send_event(ws: &mut Ws, event: &DeviceEvent) -> anyhow::Result<()> {
    ws.send(Message::Text(serde_json::to_string(event)?.into()))
        .await?;
    Ok(())
}

/// PCM16 payload generator, one frame at a time.
struct SourceIter {
    pcm: Option<Vec<u8>>,
    pos: usize,
    tone_hz: Option<f32>,
    phase: f32,
    sample_rate: u32,
}

impl SourceIter {
    fn next_payload(&mut self, samples: usize) -> Vec<u8> {
        if let Some(pcm) = &self.pcm {
            let start = self.pos.min(pcm.len());
            let end = (start + samples * 2).min(pcm.len());
            self.pos = end;
            let mut out = pcm[start..end].to_vec();
            // Pad the tail so every frame has the same size.
            out.resize(samples * 2, 0);
            return out;
        }

        let hz = self.tone_hz.unwrap_or(0.0);
        let mut out = Vec::with_capacity(samples * 2);
        for _ in 0..samples {
            let value = if hz > 0.0 {
                self.phase += std::f32::consts::TAU * hz / self.sample_rate as f32;
                if self.phase > std::f32::consts::TAU {
                    self.phase -= std::f32::consts::TAU;
                }
                (self.phase.sin() * 6000.0) as i16
            } else {
                0
            };
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }
}

fn source_iter(source: &Source, sample_rate: u32) -> SourceIter {
    match source {
        Source::Tone { hz } => SourceIter {
            pcm: None,
            pos: 0,
            tone_hz: Some(*hz),
            phase: 0.0,
            sample_rate,
        },
        Source::Silence => SourceIter {
            pcm: None,
            pos: 0,
            tone_hz: None,
            phase: 0.0,
            sample_rate,
        },
        Source::Wav { path } => SourceIter {
            pcm: Some(read_wav(path)),
            pos: 0,
            tone_hz: None,
            phase: 0.0,
            sample_rate,
        },
    }
}

/// Read a WAV as mono 16 kHz PCM16 (left channel, nearest-neighbour resample).
fn read_wav(path: &str) -> Vec<u8> {
    match read_wav_inner(path) {
        Ok(pcm) => pcm,
        Err(err) => {
            tracing::warn!(path, error = %err, "cannot read wav, sending silence");
            Vec::new()
        }
    }
}

fn read_wav_inner(path: &str) -> anyhow::Result<Vec<u8>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let samples: Vec<i16> = match spec.sample_format {
        hound::SampleFormat::Int => {
            let bits = spec.bits_per_sample.max(8) as u32;
            let shift = bits.saturating_sub(16);
            reader
                .samples::<i32>()
                .filter_map(Result::ok)
                .step_by(channels)
                .map(|s| (s >> shift).clamp(i16::MIN as i32, i16::MAX as i32) as i16)
                .collect()
        }
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .filter_map(Result::ok)
            .step_by(channels)
            .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
            .collect(),
    };

    let target = 16_000u32;
    let step = spec.sample_rate as f32 / target as f32;
    let mut out = Vec::new();
    let mut pos = 0.0f32;
    while (pos as usize) < samples.len() {
        let sample = samples[pos as usize];
        out.extend_from_slice(&sample.to_le_bytes());
        pos += step;
    }
    Ok(out)
}
