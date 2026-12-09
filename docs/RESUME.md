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
| `crates/haro-hub` | Runs: WS server, PSK handshake, loopback, keepalive, `/healthz`, registry heartbeat, mic→WAV recording |
| `crates/haro-fake-device` | Runs: tone/WAV/silence, records playback for assertions |
| `crates/haro-registry` | Runs: TOFU enrollment, lookup, hub heartbeat + config, admin panel |
| `firmware/haro-device` | **Compiles** (RAM 20.5 %, flash 72.2 %): I2S in/out, handshake, frames, events |
| Test suite | 47 Rust tests: unit, HTTP, and WebSocket end-to-end incl. registry→hub→device |
| CI | `.github/workflows/ci.yml` green: fmt + clippy `-D warnings` + tests, plus a firmware build |

Not built yet: anything smart. No STT, no TTS, no LLM, no tools, no memory vault, no Navidrome. No
firmware NVS persistence (PSK and hub URL are compiled in via `secrets.h`; re-enrollment means
reflashing, and the firmware does not call `POST /api/v1/enroll` yet).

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
PSK: back it up. Careful with `.gitignore`: `secrets.*` also matched `secrets.example.h` once and CI
caught it; the negation `!secrets.example.*` keeps the template tracked.

## Pick up exactly here

1. **Hardware bring-up** (needs the user + the boards): flash `firmware/haro-device` with a real
   `secrets.h`, run the hub with `loopback = true`, and listen. This is the only unverified part.
   Expect to tune: I2S clocking (mic 32-bit slots), LED/button pins, and whether the 500 ms playback
   buffer is enough. `scripts/dev-loopback.sh` shows the expected handshake in the logs.
2. **STT**: the hub already records each session to `{device}-{session}.wav` (`record_dir` in
   `hub.toml`). Point Whisper at that file; later, stream frames into it. Keep the audio path as the
   only writer of playback frames, so pacing stays honest.
3. **Wake word / VAD** on the hub (the WROOM has neither, 0009), then rules → tier-1 LLM → `escalate`.
4. **Firmware NVS + enrollment**: store PSK and hub URL after calling `POST /api/v1/enroll`, instead
   of compiling `secrets.h`. The registry endpoint is ready; the firmware is not.
5. **TLS (`wss`)**: server-cert pinning on the device, per 0031 v2.

## Not urgent, don't forget
- HARO: tag `haro-v1-final` is local only. Never push HARO's local branch `devices/esp32-voice`
  (commit `8356c95` contains the Wi-Fi password).
- Tier-2 provider: user exploring; OpenRouter is the default. Budget: $3 on OpenRouter — don't spend
  it casually when testing escalation.
- Benchmark a tier-1 model on Ollama (Spanish tool calling + `escalate`) before building the agent loop.
- Registry holds the only copy of the mapping and the PSKs → back it up once it is in use.
- Firmware/`hub.toml` pin choices come from HARO's working wiring (`docs/hardware.md`); the LED and
  button pins are ours and untested.
