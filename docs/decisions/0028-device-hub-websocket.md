# 0028: Device ↔ hub transport: one WebSocket per device

- **Status:** Accepted
- **Date:** 2026-12-03

## Requirements
1. Full duplex: mic up while music/replies come down.
2. Two kinds of traffic: continuous audio + small control events.
3. Control must be reliable and ordered (a lost "stop" is a visible bug).
4. Audio can tolerate some delay (100–300 ms for speech; music is buffered).
5. Implemented twice: C++ on a WROOM-32D without PSRAM, Rust on the hub.
6. Easy to debug and to fake (test the hub without hardware, the device without a hub).

## Decision
One WebSocket connection per device, to its hub (0024).
- **Binary messages** carry audio frames.
- **Text messages** carry JSON events.
- Plain `ws://` on the LAN. `wss://` reconsidered for ESP32-S3.
- Built-in ping/pong as the keepalive.

## Alternatives rejected
| Option | Why not |
|---|---|
| Raw TCP + own framing | Re-implements what WebSocket gives (framing, binary/text, keepalive); fewer tools |
| UDP (RTP-style) | Control needs its own reliability or a second channel. Only worth it for live intercom or tight sync |
| MQTT (HARO) | Broker hop is pointless with one hub per device; made for small messages, not continuous audio |
| HTTP up + stream down | Several connections to keep in sync, plus a separate event channel |

## Costs and mitigations
| Cost | Mitigation |
|---|---|
| TCP head-of-line blocking on Wi-Fi (stalls, then bursts) | Device jitter buffer; Wi-Fi resends most losses below TCP |
| A "stop" can queue behind audio already sent | Hub **paces audio at playback speed with a small lead**, never bulk. Device flushes its buffer on stop |
| RAM on the WROOM | Mono is comfortable; size buffers with the audio format; IMA-ADPCM (4:1) as fallback |
| Client-side masking (XOR) | Negligible at these rates |

## Revisit if
Live two-way audio (intercom) or sample-tight multi-room sync turn out to need UDP. Moving the audio
to UDP later doesn't change the control channel.

## Libraries (candidates)
- ESP32: `esp_websocket_client` (ESP-IDF) or arduinoWebSockets
- Hub: `axum` (WebSocket upgrade) or `tokio-tungstenite`
- Testing: `websocat`, small Python/Rust fake device and fake hub
