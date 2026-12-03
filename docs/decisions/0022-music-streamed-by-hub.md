# 0022: Music is streamed by the hub; the device only plays PCM

- **Status:** Accepted
- **Date:** 2026-12-03
- **Resolves:** 0020 open point (audio path)

## Context
The alternative was devices pulling MP3 straight from Navidrome so music survives a hub outage.
The user's view: if music can't be stopped without the hub, playing on without it has no value.
So the deciding factor is what leaves more room on the ESP32.

## Decision
- The hub fetches from Navidrome (Subsonic `stream`), decodes (`symphonia`), resamples, mixes
  (ducking under speech, TTS on top of music) and sends **PCM** to the device.
- The device has a single audio sink: a jitter buffer feeding I2S. Music, TTS replies and
  sounds all arrive the same way. No HTTP client, no TLS, no MP3 decoder on the ESP32.
- Format on the wire: decided with the protocol, starting point 16-bit PCM. Mono 22.05/24 kHz is
  ≈ 48 KB/s; stereo 44.1 kHz is ≈ 176 KB/s, well within LAN Wi-Fi.
  IMA-ADPCM (4:1, trivial to decode) is the fallback if Wi-Fi gets choppy.

## Consequences
- Frees flash and RAM on the WROOM-32D (no PSRAM), which matters for the jitter buffer.
- Stereo (0008), ducking and multi-room sync are all hub-side features. Firmware doesn't change for them.
- No hub, no music. Accepted, because no hub also means no voice control.
- The device's "without a hub" list (0017) shrinks to: LEDs, reconnecting, and a timer already counting down.
