//! Types for the device ↔ hub protocol (`docs/protocol/device.md`).
//!
//! One WebSocket per device: binary messages are audio frames (§4), text messages are JSON events
//! (§3 handshake, §5 events). This crate owns the serde types and the audio header codec so the hub
//! and its test clients can never disagree about the wire format.
//!
//! The C++ firmware mirrors these definitions by hand; keep the spec (`docs/protocol/device.md`) as
//! the source of truth and change both sides together.

pub mod audio;
pub mod events;

pub use audio::{AudioError, AudioFrame, AudioHeader, Flags, HEADER_LEN, MAGIC};
pub use events::{
    AudioConfig, AudioFormat, Auth, ButtonAction, ButtonEvent, Challenge, DeviceEvent,
    DeviceVolume, ErrorEvent, Flush, HubEvent, HubVolume, Led, LedPattern, Mic, MicState, Play,
    Ready, StateEvent, StreamKind, close, device_id_from_mac,
};

/// Protocol major version implemented by this crate (`proto` field, §3).
pub const PROTO_VERSION: u32 = 1;

/// Default frame duration in milliseconds (§3, §4).
pub const FRAME_MS: u32 = 20;

/// Sample rate for both directions in v1 (§3).
pub const SAMPLE_RATE: u32 = 16_000;

/// Largest JSON event either side accepts, in bytes (§1).
pub const MAX_EVENT_BYTES: usize = 4 * 1024;

/// Largest binary message: one audio frame (~652 bytes), with slack (§1).
pub const MAX_AUDIO_BYTES: usize = 2 * 1024;

/// Handshake step timeout (§3).
pub const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(test)]
mod tests {
    /// The spec's default frame (640-byte payload) fits the message limit with its header.
    #[test]
    fn default_frame_fits_message_limit() {
        let payload = super::audio::frame_bytes(super::SAMPLE_RATE, 1, super::FRAME_MS);
        assert_eq!(payload, 640);
        assert!(super::HEADER_LEN + payload <= super::MAX_AUDIO_BYTES);
    }
}
