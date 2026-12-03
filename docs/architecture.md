# Target architecture (draft)

```
                         ┌──────────────── Mac mini M4 (24 GB) ────────────────┐
 Kitchen                 │ native:  LLM (+vision)  Whisper  embeddings          │
  Orange Pi PC 2 ──voice─┼─▶ wake word / STT ─▶ AGENT ─▶ tools ───────────┐      │
   + USB mic (AEC)       │                       │  ▲                     │      │
  ESP32 + 2× MAX98357A ◀─┼── music (stereo) ◀────┼──┼── Music Assistant ◀─┤      │
  ESP32-CAM ──snapshot───┼─▶ vision ─────────────┘  │       ▲             │      │
                         │                          │   Navidrome         │      │
 Other rooms             │   Obsidian vault (RO) ───┤                     │      │
  ESP32 + INMP441 + amp ─┼─▶ (Mac-side wake word)   └─ Memory vault (RW) ─┘      │
  Orange Pi Zero 2       │ docker: Music Assistant, (Navidrome?), agent?         │
                         └──────────────────────────────────────────────────────┘
```

## Components
| Component | Where | Candidate |
|---|---|---|
| LLM | Mac, native | Qwen3 8B/14B or Qwen3-VL 8B via Ollama/MLX |
| STT | Mac, native | whisper.cpp / mlx-whisper, large-v3-turbo, `es` hint |
| TTS | Mac | Piper `es_ES` |
| Wake word | Orange Pi (local) or Mac (for streamed ESP32 mics) | openWakeWord |
| Agent | Mac | TBD (Python leaning). Tool-calling loop, sessions, memory |
| Music | Mac (Docker) | Music Assistant standalone → squeezelite / HTTP / AirPlay players |
| Knowledge | Mac | Obsidian vault read-only; full-text plus optional embeddings |
| Memory | Mac | Separate Obsidian-format vault the agent writes to |
| Vision | Mac | VL model on ESP32-CAM snapshots, on demand or on motion |

## Principles
- Everything local. The Mac is the only compute host.
- Satellites stay dumb; pick each device's role by what it can actually do (see `hardware.md`).
- Duck music on wake/push-to-talk; real AEC only where the hardware allows (Orange Pi).
- Grow by adding tools, not by rewriting the core.
