# Device ↔ hub protocol (draft)

Status: **in design**. Decisions are recorded in `docs/decisions/`; this file is the spec that both
implementations (C++ firmware, Rust hub) follow. Only settled parts are filled in.

## 1. Transport (0028)
- One WebSocket per device, to its own hub.
- Binary messages = audio frames. Text messages = JSON events.
- `ws://` on the LAN. WebSocket ping/pong as keepalive.

## 2. Connection and discovery
_To design._ Proposed: the device connects to the hub (stable address), found by configured URL or mDNS.

## 3. Handshake and device identity
_To design._

## 4. Audio frames
_To design:_ format per direction, frame size, header (stream id, sequence, timestamp), pacing, buffering.

## 5. Events (JSON)
_To design:_ buttons, wake/listen state, LED state, volume, stop/flush, timers, heartbeat, errors.

## 6. Failure and reconnection
_To design._
