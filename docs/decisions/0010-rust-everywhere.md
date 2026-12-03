# 0010: All project code in Rust

- **Status:** Accepted. Rust is for the hub (0018); ESP32 is C++ (0012)
- **Date:** 2026-12-03

## Decision
Everything we write is Rust: the Mac brain, the Orange Pi hub and the ESP32 firmware.

| Tier | Target | Tooling |
|---|---|---|
| Mac brain | aarch64-apple-darwin | stable Rust |
| Orange Pi hub | aarch64-unknown-linux-gnu | cross-compile from the Mac (`cross` or `cargo-zigbuild`) |
| ESP32-WROOM-32D / ESP32-CAM | Xtensa ESP32 | esp-rs (`espup` toolchain, `esp-idf-svc`/`esp-idf-hal` std) |

Third-party *services* we only call (Navidrome, possibly an inference server) don't
have to be Rust. Only our own code does.

## Consequences
- ESPHome and the HARO C# server are not reused as code, only as reference (pins, I2S settings, tool shapes).
- Music Assistant (Python) no longer fits as a core part (see 0006, under review in 0011).
- Rust candidates to evaluate: `mistral.rs` / `candle` or llama.cpp over HTTP (LLM),
  `whisper-rs` (STT, Metal), Piper via `ort` (TTS), `rustpotter` or openWakeWord models via `ort` (wake word),
  `symphonia` (audio decoding), `webrtc-audio-processing` bindings (AEC, optional).
