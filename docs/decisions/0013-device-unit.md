# 0013: The device is one box: Orange Pi + cabled ESP32

- **Status:** Superseded by 0017
- **Date:** 2026-12-03
- **Supersedes:** 0007 (device roles), 0011 (three-tier topology)

## Decision
A **device** is one 3D-printed enclosure containing:
- an **Orange Pi** (the device's computer and orchestrator),
- an **ESP32** wired to it by **cable for both power and data**. The ESP32 has no Wi-Fi in use,
- the audio front end on the ESP32 (INMP441 mic, MAX98357A amp(s), speaker(s)), plus buttons/LEDs.

Only the Orange Pi talks to the network. The device is **replicable**: build more boxes and put
them in other rooms. Every box runs the same software and differs only by config (name, room).

```
┌──────────── device (one box) ────────────┐
│  mic ─┐                                   │
│  amp ◀┤ ESP32 ══cable (power+data)══ Orange Pi ──LAN──▶ Mac (gateway) ──▶ LLM host
│ LEDs ─┘   C++                         Rust      │
└───────────────────────────────────────────┘
```

| Part | Owns |
|---|---|
| ESP32 (C++) | I2S capture and playback, buttons, LEDs. Real-time only, no network, no decisions. |
| Orange Pi (Rust) | Everything the device can do by itself (see 0016) plus the link to the gateway. |

## Consequences
- The ESP32 firmware gets simpler: no Wi-Fi, no credentials, no reconnect logic.
- The ESP32-CAM does not fit this cable-only model as-is. Whether a camera goes into a box is open.
- Hub board per box: Orange Pi Zero 2 (small, gigabit Ethernet + Wi-Fi) fits an enclosure better
  than the PC 2. The PC 2 can be the first prototype. Both have to be validated.
