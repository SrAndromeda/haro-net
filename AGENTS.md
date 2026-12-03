# AGENTS.md: context for AI coding agents

Read this first, then `docs/decisions/` (newest last).

## Summary
Cheap, identical **devices** (ESP32 + mic + amp in a 3D-printed box, Wi-Fi, USB power), one per
room, connect to a **hub**: a Rust server that runs anywhere (Mac mini today). The hub does
everything smart: wake word/VAD for boards without it, STT/TTS, routes requests through **tiers**
(rules → local LLM → stronger LLM, possibly cloud), runs tools (music from the external Navidrome,
timers, its own memory vault; the personal Obsidian vault comes in a later iteration) and streams audio back.

User's primary language: **Spanish**. The assistant replies in the user's language.
Languages: **Rust** (hub), **C++** (ESP32 firmware).

## Status
- [x] Repo created, HARO archived (tag `haro-v1-final` in HARO-Project)
- [x] Hardware inventory (`docs/hardware.md`)
- [x] Architecture: ESP32-only devices (0017) + Rust hub (0018)
- [ ] Write `docs/protocol/device.md` (device ↔ hub)
- [ ] Firmware slice: WROOM streams mic to hub over Wi-Fi, plays audio sent back (reuse HARO I2S code)
- [ ] Hub slice: accept a device, echo/loopback audio, then STT → rules → TTS
- [ ] Benchmark local LLM (tier 1) on the Mac: Spanish tool calling + `escalate` reliability
- [x] Privacy boundary v1 (0021)
- [ ] Choose the tier-2 provider

## Decisions (full text in `docs/decisions/`)
| # | Decision | Status |
|---|---|---|
| 0001 | New repo, HARO frozen at `haro-v1-final` | Accepted |
| 0003 | Fully local | Amended by 0019 (local first, cloud on escalation) |
| 0004 | LLM size class 8–14B | Proposed; amended by 0019 |
| 0005 | Obsidian: user vault read-only, separate memory vault | Accepted; amended by 0021 |
| 0008 | Stereo = one ESP32 driving two MAX98357A (L/R) | Proposed (untested) |
| 0009 | No wake word/AEC on WROOM-32D | Accepted; refined by 0017 |
| 0010 | Rust for our own code | Accepted (hub); ESP32 is C++ per 0012 |
| 0012 | ESP32 firmware in C++ (Arduino on ESP-IDF, PlatformIO) | Accepted |
| 0017 | Device = ESP32 alone, Wi-Fi, USB powered; WROOM now, S3 later | Accepted |
| 0018 | Hub = Rust server, runs anywhere; multi-hub deferred | Accepted |
| 0019 | Tiered handling: rules → local LLM → strong LLM (maybe cloud) | Accepted |
| 0021 | Privacy v1: memory vault open to all tiers; personal vault deferred | Accepted |
| 0020 | Navidrome external, already deployed; hub uses Subsonic API | Accepted |

Superseded (kept for history): 0002, 0006, 0007, 0011, 0013, 0014, 0015, 0016.

## Open questions
1. **Multiple hubs** (deferred by request): discovery, shared state, hub-to-hub.
2. **Tier 2 provider**: which one? (Privacy v1 settled in 0021; personal vault rules come with its iteration.)
3. **Escalation mechanism**: `escalate` tool on the local model (leaning) vs a separate classifier.
4. **Music path**: hub streams decoded audio (stereo, ducking, sync) vs device pulls MP3 from Navidrome directly.
5. **Device ↔ hub protocol**: WebSocket, binary PCM + JSON events (leaning). Codec on Wi-Fi: raw PCM vs ADPCM/MP3.
6. **Home Assistant**: in the picture at all?
7. **Camera**: ESP32-CAM as a separate Wi-Fi node later?
8. **Inference runtime** for tier 1 on the Mac: Ollama vs llama.cpp server vs mistral.rs.
9. **Memory vault**: note schema, location, retrieval (full text vs embeddings). Personal vault: later iteration.
10. **Project name**: `haro-local` is a working name.

## Conventions
- One decision per file: `docs/decisions/NNNN-short-title.md` (Status, Context, Decision, Consequences).
  Supersede, don't rewrite: mark old ones `Superseded by NNNN`.
- Secrets never committed (Wi-Fi, tokens). Use gitignored `secrets.*` files.
- Update the Status checklist and the Decisions table when anything changes.
