# Device ↔ hub protocol (draft)

Status: **in design**. Decisions are recorded in `docs/decisions/`; this file is the spec that both
implementations (C++ firmware, Rust hub) follow. Only settled parts are filled in.

## 1. Transport (0028)
- One WebSocket per device, to its own hub.
- Binary messages = audio frames. Text messages = JSON events.
- `ws://` on the LAN. WebSocket ping/pong as keepalive.

## 2. Connection and discovery (0029)
- The **device connects to its hub**; hubs never connect to devices.
- Device id: from the ESP32 MAC, e.g. `haro-a1b2c3`. Name/room live in the registry.
- Device boot: cached hub URL (NVS) → else ask the registry → cache → connect. Retry with backoff.
- Registry lookup API: _to design_ (likely `GET /api/devices/{device_id}/hub` → `{ "url": "ws://…" }`).
- Registry bootstrap: _open_ (configured URL vs mDNS `_haro-registry._tcp` vs both).

## 3. Handshake and device identity
_To design._

## 4. Audio frames
_To design:_ format per direction, frame size, header (stream id, sequence, timestamp), pacing, buffering.

## 5. Events (JSON)
_To design:_ buttons, wake/listen state, LED state, volume, stop/flush, timers, heartbeat, errors.

## 6. Failure and reconnection
_To design._
