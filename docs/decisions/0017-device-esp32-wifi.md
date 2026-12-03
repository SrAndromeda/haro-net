# 0017: The device is an ESP32 alone, on Wi-Fi, USB powered

- **Status:** Accepted
- **Date:** 2026-12-03
- **Supersedes:** 0013 (Orange Pi + ESP32 box), 0014 (serial link), 0016 (device autonomy)

## Context
An Orange Pi per box roughly quadruples the cost (€50–60 vs €12–20 per box) and adds a
middle software layer. The rooms have USB power nearby but no Ethernet.

## Decision
- A **device** is one ESP32 with an INMP441 mic, MAX98357A amp(s), speaker, button(s) and LEDs,
  in a 3D-printed box, **USB powered**, connected over **Wi-Fi** to a hub (0018).
- Firmware in C++ (0012). The device is a thin audio terminal: stream mic up, play audio down,
  report buttons, show state on LEDs.
- Prototype on the **ESP32-WROOM-32D** already owned. Boxes built later should use an
  **ESP32-S3 with PSRAM** (≈ €8–10): on-device wake word and echo cancellation (Espressif ESP-SR).
- The two Orange Pis become spares (possible use: running a hub, see 0018).

## What the device does without a hub
LED status, reconnecting, and finishing a timer already set. Music is streamed by the hub (0022),
so no hub means no music. Nothing smart.

## Consequences
- **WROOM-32D:** no wake word or echo cancellation on the board. The mic streams continuously to the hub,
  which runs wake word detection (16 kHz mono ≈ 32 KB/s per device). It has trouble hearing the user over its
  own music. Mitigation: the hub ducks music on wake, and the button always works.
- **ESP32-S3:** wake word and echo cancellation on the board, so audio is streamed only after wake. Needs firmware
  variants (or one firmware with build flags) for the two board types.
- Wi-Fi credentials live in a gitignored `secrets.h`. Provisioning more devices (captive portal / BLE) is a later concern.
