# 0016: Device autonomy: works offline for the basics

- **Status:** Superseded by 0017
- **Date:** 2026-12-03
- **Amends:** 0009 (wake word placement), 0006 (music playback)

## Goal
A device stays useful when the gateway or LLM is down or slow. The gateway adds intelligence, not basic function.

## Decision (proposed): what runs on the Orange Pi
| Function | On device | Notes |
|---|---|---|
| Wake word + VAD | Yes | rustpotter, or an openWakeWord ONNX model via `ort` |
| Fixed commands (play/pause/next/volume/timer/stop) | Yes | Small Spanish **grammar-limited STT** (Vosk small-es, about 40 MB, Rust bindings) |
| Timers and alarms | Yes | Local clock and state, survive gateway outages |
| Music playback | Yes | Stream from Navidrome (Subsonic), decode with `symphonia`, duck on wake, send to ESP32 |
| Canned voice replies | Yes | Pre-rendered audio clips ("vale", "temporizador de 5 minutos") or on-device Piper if fast enough |
| Open questions, Obsidian, memory, vision | No → gateway | Send the utterance audio (or local transcript) to the gateway |

Flow: wake word → local grammar STT. If it's a known command, act locally. Otherwise forward the audio to the gateway
for full STT + LLM, and play the reply audio that comes back.

## To validate on the Orange Pi (Cortex-A53, 1 GB)
- CPU use of wake word + VAD running continuously alongside music decoding.
- Vosk small-es latency and accuracy for a command grammar.
- Piper `es_ES` x_low/low speed (if slower than real time, use pre-rendered clips).
- Whether Navidrome is reached directly or through the gateway (direct gives offline music; open).
