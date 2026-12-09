//! Audio frame layout, protocol §4.
//!
//! ```text
//! off  size  field
//! 0    1     magic       0xA1
//! 1    1     flags       SPEECH | MUSIC | FINAL | DISCONTINUITY
//! 2    1     stream_id   0-255, chosen by the sender
//! 3    1     reserved    must be 0
//! 4    4     seq         u32 LE, +1 per frame within a stream
//! 8    4     timestamp   u32 LE, ms (mic: capture, playback: presentation)
//! 12   N     payload     PCM16 LE samples
//! ```

use core::fmt;

/// First byte of every audio frame (§4).
pub const MAGIC: u8 = 0xA1;

/// Header size in bytes (§4).
pub const HEADER_LEN: usize = 12;

/// Flag bits, protocol §4.
pub mod flags {
    /// Speech audio (STT/TTS): the device may apply speech volume policy.
    pub const SPEECH: u8 = 1 << 0;
    /// Music: the device may apply music volume policy.
    pub const MUSIC: u8 = 1 << 1;
    /// Last frame of the stream.
    pub const FINAL: u8 = 1 << 2;
    /// First frame after a seek/flush: drop the jitter buffer and resync.
    pub const DISCONTINUITY: u8 = 1 << 3;

    /// All bits defined in v1.
    pub const KNOWN: u8 = SPEECH | MUSIC | FINAL | DISCONTINUITY;
}

/// Frame flag bits. Unknown bits are preserved (forward compatibility).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags(u8);

impl Flags {
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn contains(self, bits: u8) -> bool {
        self.0 & bits == bits
    }

    pub const fn with(self, bits: u8) -> Self {
        Self(self.0 | bits)
    }

    pub const fn without(self, bits: u8) -> Self {
        Self(self.0 & !bits)
    }

    pub const fn is_speech(self) -> bool {
        self.contains(flags::SPEECH)
    }

    pub const fn is_music(self) -> bool {
        self.contains(flags::MUSIC)
    }

    pub const fn is_final(self) -> bool {
        self.contains(flags::FINAL)
    }

    pub const fn is_discontinuity(self) -> bool {
        self.contains(flags::DISCONTINUITY)
    }
}

impl fmt::Debug for Flags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut list = f.debug_list();
        if self.is_speech() {
            list.entry(&"SPEECH");
        }
        if self.is_music() {
            list.entry(&"MUSIC");
        }
        if self.is_final() {
            list.entry(&"FINAL");
        }
        if self.is_discontinuity() {
            list.entry(&"DISCONTINUITY");
        }
        let unknown = self.0 & !flags::KNOWN;
        if unknown != 0 {
            list.entry(&format_args!("0x{unknown:02x}"));
        }
        list.finish()
    }
}

/// The 12-byte frame header.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AudioHeader {
    pub flags: Flags,
    pub stream_id: u8,
    pub seq: u32,
    pub timestamp: u32,
}

impl fmt::Debug for AudioHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioHeader")
            .field("flags", &self.flags)
            .field("stream_id", &self.stream_id)
            .field("seq", &self.seq)
            .field("timestamp", &self.timestamp)
            .finish()
    }
}

impl AudioHeader {
    pub const fn new(flags: Flags, stream_id: u8, seq: u32, timestamp: u32) -> Self {
        Self {
            flags,
            stream_id,
            seq,
            timestamp,
        }
    }

    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[0] = MAGIC;
        out[1] = self.flags.bits();
        out[2] = self.stream_id;
        out[3] = 0;
        out[4..8].copy_from_slice(&self.seq.to_le_bytes());
        out[8..12].copy_from_slice(&self.timestamp.to_le_bytes());
        out
    }

    pub fn decode(buf: &[u8]) -> Result<Self, AudioError> {
        if buf.len() < HEADER_LEN {
            return Err(AudioError::TooShort { len: buf.len() });
        }
        if buf[0] != MAGIC {
            return Err(AudioError::BadMagic(buf[0]));
        }
        if buf[3] != 0 {
            return Err(AudioError::ReservedByte(buf[3]));
        }
        Ok(Self {
            flags: Flags::from_bits(buf[1]),
            stream_id: buf[2],
            seq: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            timestamp: u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]),
        })
    }
}

/// One audio frame: header plus PCM16 payload (§4).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AudioFrame<'a> {
    pub header: AudioHeader,
    pub payload: &'a [u8],
}

impl fmt::Debug for AudioFrame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioFrame")
            .field("header", &self.header)
            .field("payload_len", &self.payload.len())
            .finish()
    }
}

impl<'a> AudioFrame<'a> {
    pub const fn new(header: AudioHeader, payload: &'a [u8]) -> Self {
        Self { header, payload }
    }

    /// Parse a whole binary message: header + payload, payload must be whole PCM16 samples.
    pub fn decode(msg: &'a [u8]) -> Result<Self, AudioError> {
        let header = AudioHeader::decode(msg)?;
        let payload = &msg[HEADER_LEN..];
        if payload.len() % 2 != 0 {
            return Err(AudioError::OddPayload { len: payload.len() });
        }
        Ok(Self { header, payload })
    }

    /// Number of samples per channel in this frame.
    pub fn samples(&self, channels: u16) -> usize {
        let channels = channels.max(1) as usize;
        self.payload.len() / 2 / channels
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.header.encode());
        out.extend_from_slice(self.payload);
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.payload.len());
        self.encode_into(&mut out);
        out
    }
}

/// Payload size in bytes for one frame of PCM16 audio.
pub fn frame_bytes(sample_rate: u32, channels: u16, frame_ms: u32) -> usize {
    let channels = channels.max(1) as usize;
    (sample_rate as usize * channels * frame_ms as usize / 1000) * 2
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioError {
    TooShort { len: usize },
    BadMagic(u8),
    ReservedByte(u8),
    OddPayload { len: usize },
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { len } => {
                write!(
                    f,
                    "message of {len} bytes is shorter than the {HEADER_LEN}-byte header"
                )
            }
            Self::BadMagic(b) => write!(f, "bad audio magic 0x{b:02x}, expected 0x{MAGIC:02x}"),
            Self::ReservedByte(b) => write!(f, "reserved header byte is {b}, expected 0"),
            Self::OddPayload { len } => {
                write!(
                    f,
                    "payload of {len} bytes is not a whole number of PCM16 samples"
                )
            }
        }
    }
}

impl std::error::Error for AudioError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(stream_id: u8) -> AudioHeader {
        AudioHeader::new(Flags::empty().with(flags::SPEECH), stream_id, 42, 1000)
    }

    #[test]
    fn header_roundtrip() {
        let h = speech(7);
        let bytes = h.encode();
        assert_eq!(bytes[0], MAGIC);
        assert_eq!(bytes[1], flags::SPEECH);
        assert_eq!(bytes[2], 7);
        assert_eq!(bytes[3], 0);
        assert_eq!(AudioHeader::decode(&bytes).unwrap(), h);
    }

    #[test]
    fn header_layout_is_spec_exact() {
        // §4: seq at offset 4, timestamp at 8, both u32 LE.
        let h = AudioHeader::new(
            Flags::from_bits(flags::FINAL | flags::MUSIC),
            3,
            0x0102_0304,
            0x0A0B_0C0D,
        );
        assert_eq!(
            h.encode(),
            [0xA1, 0b0110, 3, 0, 4, 3, 2, 1, 0x0D, 0x0C, 0x0B, 0x0A]
        );
    }

    #[test]
    fn frame_roundtrip() {
        let payload = [0u8; 640];
        let frame = AudioFrame::new(speech(1), &payload);
        let bytes = frame.encode();
        assert_eq!(bytes.len(), HEADER_LEN + 640);
        let back = AudioFrame::decode(&bytes).unwrap();
        assert_eq!(back.header, frame.header);
        assert_eq!(back.payload, payload);
        assert_eq!(back.samples(1), 320);
    }

    #[test]
    fn spec_default_frame_size() {
        assert_eq!(frame_bytes(16_000, 1, 20), 640);
        assert_eq!(frame_bytes(24_000, 1, 20), 960);
    }

    #[test]
    fn rejects_short_message() {
        assert_eq!(
            AudioHeader::decode(&[0xA1; 11]),
            Err(AudioError::TooShort { len: 11 })
        );
    }

    #[test]
    fn rejects_bad_magic() {
        let mut bytes = speech(0).encode();
        bytes[0] = 0x00;
        assert_eq!(AudioHeader::decode(&bytes), Err(AudioError::BadMagic(0x00)));
    }

    #[test]
    fn rejects_reserved_byte() {
        let mut bytes = speech(0).encode();
        bytes[3] = 1;
        assert_eq!(
            AudioHeader::decode(&bytes),
            Err(AudioError::ReservedByte(1))
        );
    }

    #[test]
    fn rejects_odd_payload() {
        let frame = AudioFrame::new(speech(0), &[0u8; 641]);
        assert_eq!(
            AudioFrame::decode(&frame.encode()).unwrap_err(),
            AudioError::OddPayload { len: 641 }
        );
    }

    #[test]
    fn keeps_unknown_flag_bits() {
        let f = Flags::from_bits(flags::SPEECH | 0b1000_0000);
        assert!(f.is_speech());
        assert_eq!(f.bits() & !flags::KNOWN, 0b1000_0000);
    }
}
