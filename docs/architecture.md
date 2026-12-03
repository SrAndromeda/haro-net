# Target architecture (draft)

```
 Devices (one per room, Wi-Fi, USB power)        Hub (Rust, any server)                  Endpoints
 ┌───────────────────────┐                     ┌───────────────────────────────┐
 │ ESP32  (C++)          │   Wi-Fi / LAN       │ device sessions, audio streams│        ┌──────────────────┐
 │  INMP441 mic  ────────┼──── mic stream ────▶│ wake word (WROOM) · VAD       │──STT──▶│ Whisper (local)  │
 │  MAX98357A amp ◀──────┼──── audio ──────────│ router: rules → LLM tiers     │──LLM──▶│ tier 1: local    │
 │  button · LEDs  ──────┼──── events ────────▶│ agent loop + tools            │        │ tier 2: LAN/cloud│
 └───────────────────────┘                     │ TTS · music player · timers   │──TTS──▶│ Piper (local)    │
   WROOM-32D: prototype                        │ memory vault (personal: later)│        └──────────────────┘
   ESP32-S3: later (wake word + AEC on board)  └──────────┬────────────────────┘
                                                          └── Subsonic API ──▶ Navidrome (home server, external)
```

## Layers
| Layer | Language | Runs | Responsibility |
|---|---|---|---|
| Device firmware | C++ (Arduino/ESP-IDF, PlatformIO) | ESP32 | Stream mic, play audio, buttons, LEDs (0017) |
| Hub | Rust | one per device (0024); Mac mini today, any server later | Everything smart (0018) |
| Engines | third party | wherever | STT, LLM tiers, TTS, embeddings behind traits + config (0025); shared by all hubs |
| Navidrome | — | home server | Music library, external (0020) |

## Request flow
1. Wake word (hub for WROOM, device for S3) or button press → the hub ducks music, the LED shows listening.
2. VAD finds the end of the utterance → STT → transcript.
3. Router: tier 0 rules → tier 1 local LLM (tools, may `escalate`) → tier 2 strong LLM.
4. The hub runs the tools (music, timers, memory vault) → reply text → TTS → audio to the device.

## Interfaces to specify
1. Device ↔ hub: likely WebSocket: binary PCM frames + JSON events (`docs/protocol/device.md`, to write)
2. Hub ↔ engines: OpenAI-compatible HTTP (LLM); STT/TTS via HTTP or in-process, behind traits
3. Hub ↔ hub: deferred (0024)
4. Shared state: memory vault folder at a configured path (0026)

## Principles
- Devices are cheap, identical and thin. Only config differs (name, room).
- One hub per device; hubs are location-agnostic. Heavy engines are shared endpoints; shared state lives outside hubs.
- Providers are config, never design (0025).
- Local by default; escalate only when needed. v1: only the memory vault is exposed, to any tier (0021).
- Grow by adding tools to the hub, not by changing devices.
