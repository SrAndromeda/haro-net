//! Types for the device ↔ hub protocol (`docs/protocol/device.md`).
//!
//! One WebSocket per device: binary messages are audio frames (§4), text messages are JSON events
//! (§3 handshake, §5 events). This crate owns the serde types and the audio header codec so the hub
//! and its test clients can never disagree about the wire format.
//!
//! The C++ firmware mirrors these definitions by hand; keep the spec (`docs/protocol/device.md`) as
//! the source of truth and change both sides together.

/// Protocol major version implemented by this crate (`proto` field, §3).
pub const PROTO_VERSION: u32 = 1;

/// Audio frame magic byte, first byte of every binary message (§4).
pub const AUDIO_MAGIC: u8 = 0xA1;

/// Length of the audio frame header in bytes (§4).
pub const AUDIO_HEADER_LEN: usize = 12;

/// Default frame duration in milliseconds (§3, §4).
pub const FRAME_MS: u32 = 20;

/// Default sample rate for both directions in v1 (§3).
pub const SAMPLE_RATE: u32 = 16_000;

/// Largest JSON event the hub accepts, in bytes (§1).
pub const MAX_EVENT_BYTES: usize = 4 * 1024;

/// Largest binary message: one audio frame (~652 bytes), with slack (§1).
pub const MAX_AUDIO_BYTES: usize = 2 * 1024;

// Placeholders: the handshake (§3), event (§5) and audio header (§4) codecs land next, starting
// with the fake device -> real hub loop in docs/RESUME.md.
