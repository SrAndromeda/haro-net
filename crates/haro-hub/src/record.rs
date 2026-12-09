//! Microphone capture to WAV (16 kHz mono PCM16).
//!
//! Not a feature, a bridge: it lets a real device be tested before STT exists, and gives STT a file
//! to chew on. Session audio is written as `{device_id}-{session}.wav`.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavSpec, WavWriter};

pub struct Recorder {
    writer: WavWriter<BufWriter<File>>,
    path: PathBuf,
    frames: u64,
}

impl Recorder {
    pub fn create(
        dir: &str,
        device_id: &str,
        session: &str,
        sample_rate: u32,
    ) -> anyhow::Result<Self> {
        let dir = Path::new(dir);
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{device_id}-{session}.wav"));
        let spec = WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };
        let writer = WavWriter::create(&path, spec)
            .map_err(|e| anyhow::anyhow!("cannot create {}: {e}", path.display()))?;
        Ok(Self {
            writer,
            path,
            frames: 0,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Append one audio frame's payload (PCM16 LE).
    pub fn write_pcm(&mut self, payload: &[u8]) -> anyhow::Result<()> {
        for sample in payload.chunks_exact(2) {
            self.writer
                .write_sample(i16::from_le_bytes([sample[0], sample[1]]))?;
        }
        self.frames += 1;
        Ok(())
    }

    pub fn finish(self) -> anyhow::Result<(PathBuf, u64)> {
        let path = self.path;
        self.writer.finalize()?;
        Ok((path, self.frames))
    }
}
