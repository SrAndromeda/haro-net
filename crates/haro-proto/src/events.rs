//! JSON events: handshake (§3) and everything after it (§5).
//!
//! Every event is an object with a `type` string. Unknown `type`s and unknown fields are ignored by
//! the receiver (forward compatibility), so these enums never use `deny_unknown_fields`.

use serde::{Deserialize, Serialize};

/// Device → hub events (§3 `auth`, §5 table).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeviceEvent {
    /// §3 step 2.
    Auth(Auth),
    Button(ButtonEvent),
    Volume(DeviceVolume),
    State(StateEvent),
    Error(ErrorEvent),
}

/// Hub → device events (§3, §5 table).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HubEvent {
    /// §3 step 1.
    Challenge(Challenge),
    /// §3 step 3.
    Ready(Ready),
    Error(ErrorEvent),
    Play(Play),
    Flush(Flush),
    Mic(Mic),
    Led(Led),
    Volume(HubVolume),
}

/// Negotiated audio format for one direction (§3, §4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioFormat {
    pub sample_rate: u32,
    pub channels: u16,
    /// `pcm_s16le` in v1.
    pub format: String,
    pub frame_ms: u32,
}

impl AudioFormat {
    /// What both sides use in v1: 16 kHz mono PCM16, 20 ms frames.
    pub fn pcm16_mono_16k() -> Self {
        Self {
            sample_rate: 16_000,
            channels: 1,
            format: "pcm_s16le".to_owned(),
            frame_ms: 20,
        }
    }
}

/// §3 step 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    pub proto: u32,
    pub hub_id: String,
    /// 16 fresh random bytes as 32 lowercase hex chars; never reused.
    pub nonce: String,
}

/// §3 step 2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Auth {
    pub proto: u32,
    pub device_id: String,
    pub fw: String,
    /// Echo of the challenge nonce.
    pub nonce: String,
    /// `HMAC-SHA256(psk, nonce || device_id)`, 64 lowercase hex chars.
    pub mac: String,
    #[serde(default)]
    pub caps: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioFormat>,
}

/// §3 step 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ready {
    pub proto: u32,
    /// 8 hex chars, scopes the connection.
    pub session: String,
    pub hub_id: String,
    pub name: String,
    pub room: String,
    pub audio: AudioConfig,
    pub mic: MicState,
    pub led: LedPattern,
    pub volume: u8,
}

/// Per-direction formats in `ready`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioConfig {
    /// Device → hub (microphone).
    pub up: AudioFormat,
    /// Hub → device (playback).
    pub down: AudioFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MicState {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedPattern {
    Off,
    Idle,
    Listening,
    Thinking,
    Speaking,
    Error,
    NoHub,
}

/// `error` in both directions: handshake failures (§3) and device faults (§5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEvent {
    /// e.g. `auth_failed`, `unknown_device`, `i2s_mic`.
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,
}

/// Device → hub, one per edge; `long` arrives after 600 ms held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonEvent {
    pub id: String,
    pub action: ButtonAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonAction {
    Press,
    Release,
    Long,
    Double,
}

/// Device → hub: the user turned it up/down. Exactly one of the fields is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceVolume {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<i16>,
}

/// Device → hub, every 10 s and after any change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateEvent {
    pub mic: MicState,
    pub playing: bool,
    #[serde(default)]
    pub underruns: u32,
    #[serde(default)]
    pub mic_drop: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rssi: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heap: Option<u32>,
}

/// Hub → device: a stream starts, frames follow immediately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Play {
    pub stream_id: u8,
    pub kind: StreamKind,
    /// Overrides `ready.audio.down.sample_rate` for this stream (music at 24 kHz, say).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamKind {
    Speech,
    Music,
    Tone,
}

/// Hub → device: stop now and drop buffered audio (barge-in, stop command).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flush {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_id: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mic {
    pub state: MicState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Led {
    pub pattern: LedPattern,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
}

/// Hub → device: absolute volume, the hub is the source of truth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubVolume {
    pub level: u8,
}

/// §6 close codes.
pub mod close {
    /// Normal: hub shutting down or reloading config. Reconnect with backoff.
    pub const NORMAL: u16 = 1000;
    pub const GOING_AWAY: u16 = 1001;
    pub const ABNORMAL: u16 = 1006;
    /// Hub is restarting, try later.
    pub const TRY_LATER: u16 = 1013;
    /// Message too big.
    pub const TOO_BIG: u16 = 1009;
    /// Unsupported protocol major version.
    pub const UNSUPPORTED_PROTO: u16 = 4400;
    /// Bad or missing HMAC: PSK rotated, re-enroll.
    pub const AUTH_FAILED: u16 = 4401;
    /// Device id not in the registry / hub config.
    pub const UNKNOWN_DEVICE: u16 = 4404;
    /// Handshake step took longer than 5 s.
    pub const HANDSHAKE_TIMEOUT: u16 = 4408;
}

/// `haro-a1b2c3` from the MAC's last three bytes (§2).
pub fn device_id_from_mac(mac: [u8; 6]) -> String {
    format!("haro-{:02x}{:02x}{:02x}", mac[3], mac[4], mac[5])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn device_id_from_mac_uses_last_three_bytes() {
        assert_eq!(
            device_id_from_mac([0x24, 0x6F, 0x28, 0xA1, 0xB2, 0xC3]),
            "haro-a1b2c3"
        );
    }

    #[test]
    fn challenge_matches_spec_example() {
        // §3 step 1
        let raw = r#"{"type":"challenge","proto":1,"hub_id":"hub-4f2a19",
                      "nonce":"0f1e2d3c4b5a69788796a5b4c3d2e1f0"}"#;
        let event: HubEvent = serde_json::from_str(raw).unwrap();
        let HubEvent::Challenge(c) = &event else {
            panic!("{event:?}")
        };
        assert_eq!(c.proto, 1);
        assert_eq!(c.hub_id, "hub-4f2a19");
        assert_eq!(c.nonce.len(), 32);
        // Round-trips back to the same shape.
        let value: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&event).unwrap()).unwrap();
        assert_eq!(value["type"], "challenge");
    }

    #[test]
    fn auth_matches_spec_example() {
        // §3 step 2
        let raw = r#"{"type":"auth","proto":1,"device_id":"haro-a1b2c3","fw":"0.1.0",
                      "nonce":"0f1e2d3c4b5a69788796a5b4c3d2e1f0","mac":"aa",
                      "caps":["mic","spk","btn","led","vol"],
                      "audio":{"sample_rate":16000,"channels":1,"format":"pcm_s16le","frame_ms":20}}"#;
        let event: DeviceEvent = serde_json::from_str(raw).unwrap();
        let DeviceEvent::Auth(auth) = &event else {
            panic!("{event:?}")
        };
        assert_eq!(auth.device_id, "haro-a1b2c3");
        assert_eq!(auth.caps.len(), 5);
        assert_eq!(auth.audio.as_ref().unwrap(), &AudioFormat::pcm16_mono_16k());
    }

    #[test]
    fn auth_without_optional_fields() {
        let raw = r#"{"type":"auth","proto":1,"device_id":"haro-a1b2c3","fw":"0.1.0",
                      "nonce":"00","mac":"bb"}"#;
        let event: DeviceEvent = serde_json::from_str(raw).unwrap();
        let DeviceEvent::Auth(auth) = &event else {
            panic!("{event:?}")
        };
        assert!(auth.caps.is_empty());
        assert!(auth.audio.is_none());
    }

    #[test]
    fn ready_matches_spec_example() {
        // §3 step 3, including the per-direction formats.
        let raw = r#"{"type":"ready","proto":1,"session":"9c1f0a2b","hub_id":"hub-4f2a19",
                      "name":"Cocina","room":"cocina",
                      "audio":{"up":{"sample_rate":16000,"channels":1,"format":"pcm_s16le","frame_ms":20},
                               "down":{"sample_rate":16000,"channels":1,"format":"pcm_s16le","frame_ms":20}},
                      "mic":"off","led":"idle","volume":70}"#;
        let event: HubEvent = serde_json::from_str(raw).unwrap();
        let HubEvent::Ready(ready) = &event else {
            panic!("{event:?}")
        };
        assert_eq!(ready.session, "9c1f0a2b");
        assert_eq!(ready.name, "Cocina");
        assert_eq!(ready.mic, MicState::Off);
        assert_eq!(ready.led, LedPattern::Idle);
        assert_eq!(ready.audio.up.frame_ms, 20);
    }

    #[test]
    fn led_patterns_are_snake_case() {
        for (pattern, wire) in [
            (LedPattern::Off, "off"),
            (LedPattern::Idle, "idle"),
            (LedPattern::Listening, "listening"),
            (LedPattern::Thinking, "thinking"),
            (LedPattern::Speaking, "speaking"),
            (LedPattern::Error, "error"),
            (LedPattern::NoHub, "no_hub"),
        ] {
            let event = HubEvent::Led(Led {
                pattern,
                color: None,
            });
            let value: serde_json::Value = serde_json::to_value(&event).unwrap();
            assert_eq!(value["type"], "led");
            assert_eq!(value["pattern"], wire);
        }
    }

    #[test]
    fn play_and_flush() {
        let play = HubEvent::Play(Play {
            stream_id: 7,
            kind: StreamKind::Tone,
            rate: Some(24_000),
        });
        assert_eq!(
            serde_json::to_value(&play).unwrap(),
            json!({"type":"play","stream_id":7,"kind":"tone","rate":24000})
        );
        let flush = HubEvent::Flush(Flush { stream_id: None });
        assert_eq!(
            serde_json::to_value(&flush).unwrap(),
            json!({"type":"flush"})
        );
    }

    #[test]
    fn button_and_state() {
        let button = DeviceEvent::Button(ButtonEvent {
            id: "main".into(),
            action: ButtonAction::Long,
        });
        assert_eq!(
            serde_json::to_value(&button).unwrap(),
            json!({"type":"button","id":"main","action":"long"})
        );
        let state = DeviceEvent::State(StateEvent {
            mic: MicState::On,
            playing: false,
            underruns: 3,
            mic_drop: 0,
            rssi: Some(-63),
            heap: None,
        });
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            json!({"type":"state","mic":"on","playing":false,"underruns":3,"mic_drop":0,"rssi":-63})
        );
    }

    #[test]
    fn device_volume_takes_either_field() {
        let level = DeviceEvent::Volume(DeviceVolume {
            level: Some(40),
            delta: None,
        });
        assert_eq!(
            serde_json::to_value(&level).unwrap(),
            json!({"type":"volume","level":40})
        );
        let delta = DeviceEvent::Volume(DeviceVolume {
            level: None,
            delta: Some(-5),
        });
        assert_eq!(
            serde_json::to_value(&delta).unwrap(),
            json!({"type":"volume","delta":-5})
        );
    }

    #[test]
    fn ignores_unknown_fields() {
        // Forward compatibility (§5): a newer hub may add fields.
        let raw = r#"{"type":"mic","state":"on","future_field":42}"#;
        assert_eq!(
            serde_json::from_str::<HubEvent>(raw).unwrap(),
            HubEvent::Mic(Mic {
                state: MicState::On
            })
        );
    }

    #[test]
    fn rejects_unknown_type() {
        assert!(serde_json::from_str::<HubEvent>(r#"{"type":"teleport"}"#).is_err());
    }

    #[test]
    fn error_events() {
        let bad = HubEvent::Error(ErrorEvent {
            code: "auth_failed".into(),
            msg: None,
        });
        assert_eq!(
            serde_json::to_value(&bad).unwrap(),
            json!({"type":"error","code":"auth_failed"})
        );
        let fault = DeviceEvent::Error(ErrorEvent {
            code: "i2s_mic".into(),
            msg: Some("read timeout".into()),
        });
        assert_eq!(
            serde_json::to_value(&fault).unwrap(),
            json!({"type":"error","code":"i2s_mic","msg":"read timeout"})
        );
    }
}
