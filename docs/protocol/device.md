# Device ↔ hub protocol

Status: **v1 spec, ready to implement.** Both implementations follow this file: C++ firmware on the
ESP32 (0012, 0017) and the Rust hub (0018). Decisions live in `docs/decisions/`; section references
are to this document.

Conventions: numbers in JSON are integers unless stated; times are milliseconds; `PCM16` means
signed 16-bit little-endian. "Device" = one ESP32, "hub" = the Rust server that serves it (0024).

## 1. Transport (0028)
- One WebSocket per device, to its own hub, one connection at a time.
- **Binary** messages carry audio frames (§4). **Text** messages carry JSON events (§5).
- `ws://` on the LAN in v1; `wss://` with a pinned hub certificate later (0031).
- WebSocket ping/pong is the liveness check (§6). No second connection, no HTTP keepalive.
- Path: `ws://<hub-host>:<port>/device`. Max JSON message: 4 KB (reject larger, close 1009).
- Max binary message: 2 KB (one audio frame is ~650 B; larger is a bug).

## 2. Connection and discovery (0029, 0030)
The device connects to its hub; hubs never connect to devices. Device id comes from the MAC:
`haro-` + the last 3 bytes of the MAC in lowercase hex (`haro-a1b2c3`). Name and room live in the
registry.

Boot sequence:
1. Wi-Fi up (credentials in NVS, written at provisioning).
2. Try the **cached hub URL** from NVS → connect (§3). Done if it works.
3. Ask the registry: `GET <registry_url>/api/v1/devices/<device_id>/hub`
   → `{"url":"ws://…","hub_id":"…","name":"…","room":"…"}` (404 if unknown).
   Cache `url`, then connect.
4. Nothing works → backoff (§6), LED `no_hub`.

Provisioning (once, at flash time): Wi-Fi SSID/password, registry URL, and — for a device that has
never enrolled — nothing else. On first boot the device calls `POST /api/v1/enroll`
`{"device_id":"…","fw":"0.1.0"}` and stores the returned `psk` + hub URL in NVS (TOFU, 0030).
The registry URL is never discovered at runtime: no mDNS (0030).

## 3. Handshake and device identity
Runs immediately after the WebSocket is open, before any audio or other event. Four messages, in
order; any timeout is 5 s per step, and a violation closes the connection with the code in §6.

```
device                                   hub
  │──── WS connect ─────────────────────▶│
  │◀─── {"type":"challenge", …} ─────────│   1
  │──── {"type":"auth", …} ─────────────▶│   2
  │◀─── {"type":"ready", …} ─────────────│   3   (or {"type":"error", …} + close)
```

1. Hub → device, `challenge`:
```json
{ "type": "challenge", "proto": 1, "hub_id": "hub-4f2a19", "nonce": "<32 hex chars>" }
```
`nonce` is 16 fresh random bytes, different on every connection (never reused, never cached).

2. Device → hub, `auth`:
```json
{ "type": "auth", "proto": 1, "device_id": "haro-a1b2c3", "fw": "0.1.0",
  "nonce": "<echo of the challenge nonce>",
  "mac": "<HMAC-SHA256(psk, nonce || device_id) as 64 hex chars>",
  "caps": ["mic", "spk", "btn", "led", "vol"],
  "audio": { "sample_rate": 16000, "channels": 1, "format": "pcm_s16le", "frame_ms": 20 } }
```
- `mac` input is the ASCII concatenation of the nonce string and the device id string.
- `caps` are hints: the hub must not require any of them.
- `audio` is what the device can do; the hub picks the effective format in `ready`.
- `proto` here is the major version the device implements.

3. Hub → device, `ready`:
```json
{ "type": "ready", "proto": 1, "session": "<8 hex chars>", "hub_id": "hub-4f2a19",
  "name": "Cocina", "room": "cocina",
  "audio": { "up": { "sample_rate": 16000, "channels": 1, "format": "pcm_s16le", "frame_ms": 20 },
             "down": { "sample_rate": 16000, "channels": 1, "format": "pcm_s16le", "frame_ms": 20 } },
  "mic": "off", "led": "idle", "volume": 70 }
```
- `session` scopes everything until the connection closes; the hub generates it.
- `mic`/`led`/`volume` are the initial device state (the hub is the state machine, §5).
- v1 uses 16 kHz mono PCM16 both ways. The device may be told 24 kHz down (music) later; the field
  is there so the firmware doesn't hard-code the rate.

4. On failure the hub sends `{"type":"error","code":"auth_failed"}` and closes with 4401 (§6).
   On major-version mismatch: `{"type":"error","code":"unsupported_proto"}` and close 4400.

Rules:
- Identity is the `device_id` in `auth`; the hub looks up its PSK in its config (0030).
- Unknown `device_id` → `{"type":"error","code":"unknown_device"}` + close 4404.
- The hub never trusts a device name, room, or volume from the device's JSON.
- A reconnect always starts at `challenge`; nothing survives across connections except NVS state.

## 4. Audio frames
Binary WebSocket messages, exactly one audio frame each. 12-byte header, then payload:

```
off  size  field       meaning
0    1     magic       0xA1 (audio frame v1); other values: ignore the message
1    1     flags       bit0 SPEECH, bit1 MUSIC, bit2 FINAL (last frame of the stream),
                      bit3 DISCONTINUITY (first frame after a seek/flush)
2    1     stream_id   0-255, chosen by the sender; new stream = new id (wraps)
3    1     reserved    must be 0
4    4     seq         u32 LE, +1 per frame within a stream_id, wraps
8    4     timestamp   u32 LE, ms; mic = capture time, playback = presentation time
12   N     payload     PCM16 samples
```

- Payload size: `frame_ms` of audio. At 16 kHz mono 20 ms that is 320 samples = **640 bytes**
  (652-byte message). A frame with a payload that is not a multiple of 2 is dropped.
- **Direction is implied**: device → hub is always mic, hub → device is always playback. No
  direction field, no multiplexing of several streams in one direction — one active playback stream
  at a time in v1.
- `stream_id` and `FINAL` tell the device when its buffer is complete; `DISCONTINUITY` lets it drop
  its jitter buffer and resync without guessing.
- Unknown `magic` or a `reserved` byte that is not 0: drop the frame, count it, don't close.

Mic (device → hub):
- One frame per 20 ms, sent as captured; no batching, no buffering beyond one frame.
- If the socket can't take it, the device **drops the newest** frame (bounded queue of 2) and counts
  a `mic_drop` (§5 `state`); audio quality degrades instead of latency.
- The device streams mic only while the hub says so (§5 `mic`). v1 is **half-duplex**: the hub turns
  mic off while it plays audio (no AEC on the WROOM, 0009) and back on ~200 ms after the last frame.

Playback (hub → device):
- The hub paces frames at playback speed with a **150–300 ms lead**; never bulk-sends a whole reply.
- The device buffers up to ~500 ms and reports underruns in `state`. Underrun → play silence, don't
  stall the buffer; drop frames that arrive more than 1 s late.
- `flush` (§5) discards the buffer immediately; the next stream uses a new `stream_id` with
  `DISCONTINUITY` set.
- Music and speech use the same frame layout; `MUSIC` only changes volume policy on the device.

## 5. Events (JSON)
Every event is a JSON object with a `type` string. Unknown `type` and unknown fields are ignored
(forward compatibility). No message IDs, no acknowledgements: ordering is the WebSocket's job, and
the state messages below make loss self-healing.

### Device → hub
| `type` | Fields | When |
|---|---|---|
| `auth` | §3 | handshake |
| `button` | `id` ("main"), `action` ("press", "release", "long", "double") | each edge; `long` after 600 ms held |
| `volume` | `level` 0–100, or `delta` ± | user turned it up/down (knob or button) |
| `state` | `mic` ("on"/"off"), `playing` bool, `underruns` u32, `mic_drop` u32, `rssi` int, `heap` u32 | every 10 s and after any change |
| `error` | `code` ("i2s_mic", "i2s_spk", "wifi", "low_heap"), `msg` | once per occurrence, rate-limited |

### Hub → device
| `type` | Fields | Meaning |
|---|---|---|
| `challenge`, `ready`, `error` | §3 | handshake |
| `play` | `stream_id`, `kind` ("speech"/"music"/"tone"), `rate` optional | a stream starts; frames follow immediately |
| `flush` | `stream_id` optional (all streams if absent) | stop now, drop buffered audio (barge-in, stop command) |
| `mic` | `state` ("on"/"off") | start/stop capturing |
| `led` | `pattern` ("off","idle","listening","thinking","speaking","error","no_hub"), `color` [r,g,b] optional | visual state |
| `volume` | `level` 0–100 | absolute set (hub is the source of truth) |

LED patterns are the device's business (it owns the pixel/ring); the hub only names a state.

Timer tones, alarms and TTS all arrive as audio streams — there is no `tone` or `timer` event in v1.
The hub synthesises the beep into PCM like any other audio.

## 6. Failure and reconnection
| Close code | Meaning | Device behaviour |
|---|---|---|
| 1000 | normal (hub shutting down, config reload) | reconnect with backoff |
| 1001 / 1006 | going away / abnormal (Wi-Fi drop, TCP reset) | reconnect with backoff |
| 4400 | unsupported `proto` | stop, LED `error` (needs new firmware) |
| 4401 | `auth_failed` | stop, LED `error` (PSK rotated: delete and re-enroll in the panel) |
| 4404 | `unknown_device` | ask the registry (§2), then connect; if still unknown, enroll or backoff |
| 4408 | handshake timeout | backoff |
| 1013 | try again later (hub restarting) | backoff, honour `Retry-After` if present |

Backoff: 1 s, 2 s, 4 s, 8 s, 16 s, capped at 30 s, plus 0–500 ms jitter. Reset on a successful
`ready`. Reconnect attempts: cached hub URL first, registry only on 4404 or after 3 consecutive
failures.

Keepalive: the hub sends a WebSocket ping every 10 s; three unanswered pings (30 s) → drop the
connection. Independently, the device sends `state` every 10 s, so the hub also notices silence.

On disconnect:
- Device: stop mic, flush playback buffer, LED `no_hub`, keep NVS (nothing to save).
- Hub: end the session, stop pacing, mark the device offline in its status, keep the conversation
  state it wants (the hub may keep context for a grace period; the protocol doesn't care).
- Streams never survive a reconnect; the hub replays from a new `stream_id` if a reply was cut.

No clock synchronisation in v1: `timestamp` is only meaningful within one connection, and TLS (which
would need a real clock) is deferred to 0031 v2.

## 7. Deliberately out of scope for v1
- Multiple audio streams per direction (intercom, multi-room sync) — one playback stream only.
- Compression (IMA-ADPCM 4:1) — a fallback if Wi-Fi or RAM forces it (0028); the header has room for
  a `format` byte if it ever becomes per-frame.
- Device-initiated actions other than the events above (no file transfer, no OTA in this protocol).
- Hub ↔ hub messaging (0024) and hub ↔ registry details, except the two device-facing calls in §2.

## 8. Reference implementations
| Side | Code | Test |
|---|---|---|
| Device (real) | `firmware/haro-device` (C++, PlatformIO) | compiles; no hardware run yet |
| Device (fake) | `crates/haro-fake-device` (Rust) | used by the hub's integration tests |
| Hub | `crates/haro-hub` (Rust, axum) | `cargo test -p haro-hub` (real sockets, §3–§5) |
| Types | `crates/haro-proto` (Rust) | deserialises the JSON examples in this file verbatim |

`scripts/dev-loopback.sh` runs a hub with `loopback = true` (a development mode, not a feature) and a
fake device, so the whole handshake, frame layout and event path can be watched without a board.
