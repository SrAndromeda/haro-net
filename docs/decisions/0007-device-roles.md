# 0007: Device roles by hardware capability

- **Status:** Superseded by 0013
- **Date:** 2026-12-03

## Decision
| Device | Role |
|---|---|
| Orange Pi PC 2 + USB mic | Kitchen voice satellite (wake word, AEC, local) |
| ESP32-WROOM-32D + 2× MAX98357A | Kitchen stereo speaker |
| ESP32-CAM | Snapshots for vision |
| ESP32-WROOM-32D + INMP441 + MAX98357A | Other rooms: push-to-talk / streamed mic + mono music |
| Orange Pi Zero 2 | Spare satellite / music endpoint |

See `docs/hardware.md` for capability limits.

## Consequences
The kitchen needs a USB mic for the Orange Pi PC 2 (only missing hardware for v1).
