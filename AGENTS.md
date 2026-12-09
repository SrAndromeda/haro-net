# AGENTS.md: context for AI coding agents (haro-net)

> **Picking this up after a break? Read `docs/RESUME.md` first.**

Read this first, then `docs/decisions/` (newest last).

## Summary
Cheap, identical **devices** (ESP32 + mic + amp in a 3D-printed box, Wi-Fi, USB power), one per
room, connect to a **hub**, one hub per device (0024), found through a central **registry** that also becomes the admin panel (0029): a Rust server that runs anywhere (Mac mini today). The hub does
everything smart: wake word/VAD for boards without it, STT/TTS, routes requests through **tiers**
(rules → local LLM → stronger LLM, possibly cloud), runs tools (music from the external Navidrome,
timers, its own memory vault; the personal Obsidian vault comes in a later iteration) and streams audio back.

User's primary language: **Spanish**. The assistant replies in the user's language.
Languages: **Rust** (hub), **C++** (ESP32 firmware).

## Status
- [x] Repo created, HARO archived (tag `haro-v1-final` in HARO-Project)
- [x] Hardware inventory (`docs/hardware.md`)
- [x] Architecture: ESP32-only devices (0017) + Rust hub (0018)
- [x] Write `docs/protocol/device.md` (device ↔ hub): transport, handshake, audio, events, failure
- [x] Repo created on GitHub (`SrAndromeda/haro-net`), cargo workspace + three crates (0032)
- [x] `haro-proto`: audio frame codec + handshake/event types, 22 tests (protocol §3–§5)
- [x] Fake device (Rust) → real hub: handshake + tone/WAV loopback (6 socket tests)
- [x] Registry slice: enrollment, device → hub lookup, hub heartbeat, admin panel (0033)
- [x] Hub slice: accept a device, authenticate it, loop audio back (`scripts/dev-loopback.sh`)
- [x] Firmware written and compiling (RAM 20.5 %, flash 72.2 %); **not yet run on hardware**
- [ ] Firmware bring-up on the WROOM: I2S tuning, LED/button pins, real latency
- [x] Hub → registry heartbeat: hub learns devices + PSKs, applies config on version change
- [ ] STT → rules → tier-1 LLM → TTS; wake word/VAD on the hub
- [ ] Benchmark tier-1 model on Ollama: Spanish tool calling + `escalate` reliability
- [x] Privacy boundary v1 (0021), music path (0022), memory design (0023)
- [x] Remaining design questions settled (0024–0027, 0030); project named **haro-net**
- [x] Device ↔ hub protocol (`docs/protocol/device.md`) and device auth (0031)

## Decisions (full text in `docs/decisions/`)
| # | Decision | Status |
|---|---|---|
| 0001 | New repo, HARO frozen at `haro-v1-final` | Accepted |
| 0003 | Fully local | Amended by 0019 (local first, cloud on escalation) |
| 0005 | Obsidian: separate memory vault; personal vault read-only | Accepted; amended by 0021 |
| 0008 | Stereo = one ESP32 driving two MAX98357A (L/R) | Proposed (untested) |
| 0009 | No wake word/AEC on WROOM-32D | Accepted; refined by 0017 |
| 0010 | Rust for our own code | Accepted (hub); ESP32 is C++ per 0012 |
| 0012 | ESP32 firmware in C++ (Arduino on ESP-IDF, PlatformIO) | Accepted |
| 0017 | Device = ESP32 alone, Wi-Fi, USB powered; WROOM now, S3 later | Accepted |
| 0018 | Hub = Rust server, runs anywhere | Accepted; multi-hub in 0024 |
| 0019 | Tiered handling: rules → local LLM (`escalate` tool) → strong LLM | Accepted |
| 0020 | Navidrome external, already deployed; hub uses Subsonic API | Accepted |
| 0021 | Privacy v1: memory vault open to all tiers; personal vault deferred | Accepted |
| 0022 | Music streamed by the hub as PCM; device only plays | Accepted |
| 0023 | Memory vault: atomic typed notes, supersede, core profile + hybrid search, consolidation | Accepted |
| 0024 | One hub per device (distributed); shared state outside hubs | Proposed; discovery in 0029 |
| 0025 | Engines provider-agnostic via traits + config (defaults: Ollama, OpenRouter) | Accepted |
| 0026 | Memory vault path is a hub parameter; v1 on the Mac | Accepted |
| 0027 | Deferred: Home Assistant (future tool), camera per device, personal vault | Accepted |
| 0028 | Device ↔ hub transport: one WebSocket (binary audio, JSON events) | Accepted |
| 0029 | Central registry maps device → hub; device caches its hub; grows into admin panel | Accepted |
| 0030 | Registry bootstrap = saved URL; registry owns hub config; axum + htmx panel; admin/hub keys | Accepted |
| 0031 | Device ↔ hub auth: per-device PSK + HMAC challenge now, pinned-TLS `wss` later; no key pairs | Accepted |
| 0032 | One repo: cargo workspace (`haro-proto`, `haro-hub`, `haro-registry`) + `firmware/` | Accepted |
| 0033 | Registry: JSON state (atomic rewrite), panel with plain forms (no Askama/htmx yet) | Accepted |

Superseded (kept for history): 0002, 0004, 0006, 0007, 0011, 0013, 0014, 0015, 0016.

## Open questions
1. **Firmware bring-up**: how much of the I2S clocking/pins survives contact with the real boards
   (`docs/hardware.md` pins are HARO's; LED and button are ours). Next step per `docs/RESUME.md`.
2. **Registry storage**: SQLite vs an atomically rewritten JSON file (0030 leaves it to implementation).
3. **Hub ↔ hub**: discovery and messages for cross-room features (0024). Not needed for v1.
4. **Concurrent memory writes** from several hubs: locking strategy (0024).
5. **PSK delivery on re-enrollment**: today deletion in the panel rotates it; decide if a
   serial/USB re-provision path is needed when a device is offline or its NVS is wiped (0030).

## Conventions
- One decision per file: `docs/decisions/NNNN-short-title.md` (Status, Context, Decision, Consequences).
  Supersede, don't rewrite: mark old ones `Superseded by NNNN`.
- Secrets never committed (Wi-Fi, tokens). Use gitignored `secrets.*` files.
- Update the Status checklist and the Decisions table when anything changes.
