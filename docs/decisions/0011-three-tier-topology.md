# 0011: Three tiers: Mac brain, Orange Pi hub, ESP32 audio I/O

- **Status:** Superseded by 0013
- **Date:** 2026-12-03

## Decision (proposed)
```
ESP32 (mic/speaker/camera)  ◀──LAN──▶  Orange Pi hub  ◀──LAN──▶  Mac brain
   dumb I/O                             always on, real time      heavy AI + knowledge
```

| Tier | Owns |
|---|---|
| **ESP32** | Capture mic PCM, play PCM, buttons/LEDs, camera snapshots. No logic. |
| **Orange Pi hub** | Device registry and connections; wake word + VAD on the streamed mics; audio routing; **music playback** (fetch from Navidrome, decode, mix, duck, stream to ESP32 speakers, stereo L/R); timers/alarms; room state. Keeps simple commands working when the Mac is busy. |
| **Mac brain** | STT, LLM + agent loop and tools, TTS, vision, Obsidian (RO) + memory vault, sessions. |

Hub → Mac: "here is an utterance (audio), from room X". Mac → hub: reply audio + actions (play/pause/volume/timer).

## Why
- Speech recognition and TTS can't run well on an A53 with 1 GB, so they go to the Mac along with the LLM.
- Real-time audio needs a small, always-on, predictable box: the hub.
- Music playback on the hub replaces Music Assistant and fits Rust (0010).

## Open
- One hub for the whole house (all ESP32s connect to it) vs one per zone. Start with one.
- Which board is the hub: Orange Pi PC 2 (proposed) or Zero 2.
- Wire protocol ESP32 ↔ hub (raw PCM over TCP/UDP/WebSocket) and hub ↔ Mac (HTTP/WebSocket).
- AEC on the hub: possible because the hub knows what it sends to the speaker, but network jitter makes it hard. Start with ducking.
