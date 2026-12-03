# 0009: Wake word and AEC never on WROOM-32D

- **Status:** Accepted; placement refined by 0016 (wake word on the device Orange Pi)
- **Date:** 2026-12-03

## Context
The WROOM-32D has no PSRAM: on-device wake word (microWakeWord) and acoustic echo
cancellation are not realistic. A board playing music hears its own music.

## Decision
- Orange Pi satellites run wake word (openWakeWord) and software AEC locally.
- WROOM voice nodes either use push-to-talk, or stream their mic continuously to the Mac
  (16 kHz mono ≈ 256 kbps) where wake word detection runs for all of them.
- Music is ducked on wake/push-to-talk on any device without AEC.

## Consequences
- Mac-side wake word uses a little continuous CPU per streaming device: acceptable.
- Kitchen voice quality depends on the Orange Pi + USB mic (0007).
