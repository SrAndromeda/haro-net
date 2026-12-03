# Target architecture (draft)

```
 ┌──────── device (box, replicable) ────────┐
 │ INMP441 ─┐                                │          ┌──────── Mac mini ─────────┐       ┌── LLM host ──┐
 │ MAX98357A◀┤ESP32═USB═Orange Pi            │          │ GATEWAY (Rust)            │ HTTP  │ today: Mac   │
 │ LEDs/btn ─┘ C++       Rust:               │   LAN    │  device registry, auth    │──────▶│ (Ollama/     │
 │                       wake word, VAD     ─┼─────────▶│  sessions, agent + tools  │       │  llama.cpp)  │
 │                       local commands      │          │  Obsidian RO, memory RW   │       │ later:       │
 │                       timers              │          │  STT / TTS (swappable)    │       │ external     │
 │                       music player ───────┼─▶ Navidrome (direct or via gateway?) │       └──────────────┘
 └───────────────────────────────────────────┘          └───────────────────────────┘
```

## Layers
| Layer | Language | Runs | Responsibility |
|---|---|---|---|
| ESP32 firmware | C++ (Arduino/ESP-IDF, PlatformIO) | in the box | I2S mic/speaker, buttons, LEDs. Serial link to the Pi (0014) |
| Device runtime | Rust | Orange Pi in the box | Autonomous basics (0016), link to the gateway |
| Gateway | Rust | Mac mini | Intelligence and knowledge; proxy to inference (0015) |
| Inference | any (third party) | Mac now, external later | LLM (+vision), maybe STT/TTS |

## Interfaces to specify
1. ESP32 ↔ Pi: framed serial protocol (`docs/protocol/esp32-link.md`)
2. Pi ↔ gateway: device protocol (probably WebSocket: audio up/down + JSON events)
3. Gateway ↔ inference: OpenAI-compatible HTTP

## Principles
- A device is one box and works on its own for the basics. The gateway makes it smart.
- Devices only talk to the gateway. Where inference runs is the gateway's business.
- Same software on every box. Only config differs.
- Grow by adding tools at the gateway, not by changing devices.
