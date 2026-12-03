# AGENTS.md: context for AI coding agents

Read this first, then `docs/decisions/` (newest last).

## Summary
Fully local assistant hosted on a Mac mini M4 (24 GB). Kitchen voice assistant and
music player first. Reads the user's Obsidian vault (read-only) and keeps its own
memory vault. Plays from Navidrome. Will grow into vision (ESP32-CAM) and
stereo/multi-room audio.

Primary language of the user: **Spanish**. The assistant replies in the user's language.

## Status
- [x] Repo created, HARO archived (tag `haro-v1-final` in HARO-Project)
- [x] Hardware inventory (`docs/hardware.md`)
- [ ] Benchmark local LLMs on the Mac (speed + Spanish tool calling)
- [ ] Decide on the open questions below
- [ ] First vertical slice: text chat → LLM → Navidrome tool

## Decisions (summary; full text in `docs/decisions/`)
| # | Decision | Status |
|---|---|---|
| 0001 | New repo, HARO frozen at `haro-v1-final` | Accepted |
| 0002 | Mac mini M4 24 GB is the only compute host. AI runs natively (Metal), not in Docker | Accepted |
| 0003 | Fully local: no cloud AI services | Accepted |
| 0004 | Local model size class: 8–14B, 4-bit quantized | Proposed (pending benchmark) |
| 0005 | Obsidian: user vault read-only, separate agent memory vault | Accepted |
| 0006 | Music: Navidrome as library; playback via Music Assistant standalone | Under review (0011 moves playback to the hub) |
| 0007 | Device roles per hardware capability (see hardware.md) | Accepted |
| 0008 | Stereo = one ESP32 driving two MAX98357A (L/R) on a shared I2S bus | Proposed (untested) |
| 0009 | Wake word/AEC never on WROOM-32D; on the Mac or an Orange Pi | Accepted (placement refined by 0011: hub) |
| 0010 | Rust for our code on the Mac and the Orange Pi | Accepted (ESP32 part amended by 0012) |
| 0012 | ESP32 firmware in C++ (Arduino on ESP-IDF, PlatformIO) | Accepted |
| 0011 | Three tiers: Mac brain / Orange Pi hub / ESP32 audio I/O | Proposed |

## Open questions
1. **Home Assistant**: in the picture (lights, etc.) or fully standalone?
2. ~~Language~~: decided. Rust on Mac + hub (0010), C++ on ESP32 (0012).
3. **Model choice**: Qwen3 8B vs 14B vs Gemma 3 12B vs Qwen3-VL 8B (single model for chat and vision?).
   Needs the benchmark.
4. **Inference runtime**: Ollama vs llama.cpp server vs MLX (mlx-lm). Ollama 0.40 already installed.
5. **Wire protocols**: ESP32 ↔ hub (raw PCM over TCP/UDP/WebSocket?) and hub ↔ Mac. ESPHome is out (0010).
9. **Hub board**: Orange Pi PC 2 vs Zero 2; one hub for the house vs one per zone.
10. **Inference in Rust**: mistral.rs / candle as libraries vs llama.cpp/Ollama over HTTP.
6. **Kitchen mic**: USB conference mic on the Orange Pi PC 2 now; ReSpeaker Lite / ESP32-S3 later?
7. **Obsidian retrieval**: plain full-text search vs embeddings vs both. Where is the vault (path, sync)?
8. **Project name**: `haro-local` is a working name.

## Conventions
- One decision per file: `docs/decisions/NNNN-short-title.md` (Status, Context, Decision, Consequences).
  Supersede, don't rewrite: mark old ones `Superseded by NNNN`.
- Secrets never committed (Wi-Fi, tokens). Use gitignored `secrets.*` files.
- Update the Status checklist and the Decisions table when anything changes.
