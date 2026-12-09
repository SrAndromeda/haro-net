# Resume here

Checkpoint written **2026-12-09** (night session). The design is closed for v1 and the first slice
exists and runs without hardware. Repo: `/Users/jorge/Documents/OwnProjects/haro-net`, branch `main`,
remote `origin` = `https://github.com/SrAndromeda/haro-net` (public). Tag: `slice-1-loopback`.

## Where things stand

```
ESP32 device (C++, Wi-Fi, USB power)  ──WebSocket──▶  its own hub (Rust)  ──▶ engines (none yet)
        │                                                 │                └─▶ Navidrome (none yet)
        └── "where is my hub?" ──▶ REGISTRY (Rust+HTML) ◀── heartbeat       └─▶ memory vault (none yet)
                                      └── admin panel
```

| Piece | State |
|---|---|
| `docs/` | Design closed: 0001–0033, protocol spec complete (§1–§8) |
| `crates/haro-proto` | Done: §4 audio codec, §3/§5 serde types, spec-exact tests |
| `crates/haro-hub` | Runs: WS server, PSK handshake, loopback, keepalive, `/healthz` |
| `crates/haro-fake-device` | Runs: tone/WAV/silence, records playback for assertions |
| `crates/haro-registry` | Runs: TOFU enrollment, lookup, hub heartbeat + config, admin panel |
| `firmware/haro-device` | **Compiles** (RAM 20.5 %, flash 72.2 %): I2S in/out, handshake, frames, events |
| Test suite | 44 Rust tests + 6 end-to-end socket tests; `cargo test --workspace` |

Not built yet: anything smart. No STT, no TTS, no LLM, no tools, no memory vault, no Navidrome, no
hub → registry heartbeat client (the registry endpoint exists, nothing calls it periodically), no
firmware NVS persistence (PSK and hub URL are compiled in via `secrets.h`; re-enrollment means
reflashing).

## How to run it

```sh
cargo test --workspace                 # 44 tests, including real WebSocket sessions
scripts/dev-loopback.sh                # hub + fake device + echo, one command
scripts/dev-loopback.sh --wav voice.wav

pio run -d firmware/haro-device        # firmware build (needs include/secrets.h)
```

Registry (needs `registry.toml`, copy `crates/haro-registry/registry.example.toml`):

```sh
cargo run -p haro-registry -- registry.toml   # http://127.0.0.1:8790/admin
```

Hub (needs `hub.toml`, copy `crates/haro-hub/hub.example.toml`):

```sh
cargo run -p haro-hub -- hub.toml
```

Secrets: `secrets.*`, `hub.toml`, `registry.toml`, `registry.json`,
`firmware/haro-device/include/secrets.h` are all gitignored. `registry.json` contains every device
PSK: back it up.

## Pick up exactly here

1. **Hardware bring-up** (needs the user + the boards): flash `firmware/haro-device` with a real
   `secrets.h`, run the hub with `loopback = true`, and listen. This is the only unverified part.
   Expect to tune: I2S clocking (mic 32-bit slots), LED/button pins, and whether the 500 ms playback
   buffer is enough. `scripts/dev-loopback.sh` shows the expected handshake in the logs.
2. **Hub → registry heartbeat client**: the registry already answers
   `POST /api/v1/hubs/{hub_id}/heartbeat` with the hub config (devices + PSKs + `config_version`).
   The hub still reads a TOML. Needs the hub to make `devices` mutable (`RwLock`) and to apply config
   on version change. This is what makes 0030 real.
3. **STT**: hub records mic frames to a WAV, then Whisper. Keep the audio path as the only writer of
   playback frames, so pacing stays honest.
4. **Wake word / VAD** on the hub (the WROOM has neither, 0009), then rules → tier-1 LLM → `escalate`.
5. **Firmware NVS**: store PSK + hub URL after enrollment instead of `secrets.h`.

## Not urgent, don't forget
- HARO: tag `haro-v1-final` is local only. Never push HARO's local branch `devices/esp32-voice`
  (commit `8356c95` contains the Wi-Fi password).
- Tier-2 provider: user exploring; OpenRouter is the default. Budget: $3 on OpenRouter — don't spend
  it casually when testing escalation.
- Benchmark a tier-1 model on Ollama (Spanish tool calling + `escalate`) before building the agent loop.
- Registry holds the only copy of the mapping and the PSKs → back it up once it is in use.
- Firmware/`hub.toml` pin choices come from HARO's working wiring (`docs/hardware.md`); the LED and
  button pins are ours and untested.
