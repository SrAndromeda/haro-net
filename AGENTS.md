# AGENTS.md: context for AI coding agents

Read this first, then `docs/decisions/` (newest last).

## Summary
A replicable **device** (3D-printed box: Orange Pi + USB-cabled ESP32 with mic/amp) acts as a
mostly autonomous kitchen assistant and music player. Devices talk only to a **gateway** on
the Mac mini, which holds the intelligence (agent, tools, Obsidian vault read-only, its own memory
vault, Navidrome) and proxies to an **inference endpoint** (on the Mac today, external later).

User's primary language: **Spanish**. The assistant replies in the user's language.
Languages: Rust (device runtime + gateway), C++ (ESP32 firmware).

## Status
- [x] Repo created, HARO archived (tag `haro-v1-final` in HARO-Project)
- [x] Hardware inventory (`docs/hardware.md`)
- [x] Device concept (0013) and gateway role (0015)
- [ ] Identify the USB-UART chip on the WROOM-32D boards (decides stereo bandwidth, 0014)
- [ ] Benchmark the Orange Pi: wake word, Vosk small-es, Piper (0016)
- [ ] Benchmark LLMs on the Mac (0004)
- [ ] Write `docs/protocol/esp32-link.md`
- [ ] First slice: ESP32 mic → serial → Pi → plays back through the ESP32 speaker (loopback)

## Decisions (full text in `docs/decisions/`)
| # | Decision | Status |
|---|---|---|
| 0001 | New repo, HARO frozen at `haro-v1-final` | Accepted |
| 0002 | Mac is the only compute host | Amended by 0015 |
| 0003 | Fully local: no cloud AI services | Accepted (check against 0015 "external") |
| 0004 | LLM size class 8–14B, 4-bit | Proposed (pending benchmark) |
| 0005 | Obsidian: user vault read-only, separate memory vault | Accepted |
| 0006 | Music via Music Assistant | Superseded by 0016 |
| 0007 | Device roles by board | Superseded by 0013 |
| 0008 | Stereo = one ESP32 driving two MAX98357A (L/R) | Proposed (untested) |
| 0009 | No wake word/AEC on WROOM-32D | Accepted; refined by 0016 |
| 0010 | Rust for our code (Mac + Orange Pi) | Accepted; ESP32 amended by 0012 |
| 0011 | Three tiers over the network | Superseded by 0013 |
| 0012 | ESP32 firmware in C++ (Arduino on ESP-IDF, PlatformIO) | Accepted |
| 0013 | Device = one box: Orange Pi + cabled ESP32, replicable | Accepted |
| 0014 | ESP32 ↔ Pi link: USB serial, framed protocol | Proposed |
| 0015 | Mac = gateway; inference behind a swappable HTTP endpoint | Accepted |
| 0016 | Device autonomy: wake word, local commands, timers, music on the Pi | Proposed |

## Open questions
1. **"Externalized" LLM**: another machine on the LAN (stays fully local) or a cloud provider?
2. **Home Assistant**: in the picture at all, or fully standalone?
3. **Orange Pi per box**: Zero 2 (small) vs PC 2 (prototype). Future boxes: same model?
4. **Navidrome access**: devices stream directly (works offline from the gateway) or via the gateway?
5. **Camera**: does a box get a camera (needs a wired camera, not the Wi-Fi ESP32-CAM), or a separate unit?
6. **Device ↔ gateway protocol**: WebSocket with audio frames + JSON events (leaning).
7. **Inference runtime** on the Mac for now: Ollama vs llama.cpp server vs mistral.rs.
8. **Obsidian retrieval**: full text vs embeddings vs both. Vault path and sync?
9. **Project name**: `haro-local` is a working name.

## Conventions
- One decision per file: `docs/decisions/NNNN-short-title.md` (Status, Context, Decision, Consequences).
  Supersede, don't rewrite: mark old ones `Superseded by NNNN`.
- Secrets never committed (Wi-Fi, tokens). Use gitignored `secrets.*` files.
- Update the Status checklist and the Decisions table when anything changes.
