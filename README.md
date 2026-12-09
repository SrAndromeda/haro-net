# haro-net

[![ci](https://github.com/SrAndromeda/haro-net/actions/workflows/ci.yml/badge.svg)](https://github.com/SrAndromeda/haro-net/actions/workflows/ci.yml)

A home assistant: cheap ESP32 voice devices in each room, each connected over Wi-Fi to its own Rust hub.
Hubs run on any home server (Mac mini today).

- **Kitchen assistant and music player** first.
- **Its own Obsidian-format vault for memory.** Read-only access to the personal vault comes in a later iteration.
- **Navidrome** as the music library.
- Grows over time: camera vision, stereo/multi-room audio, more tools.

Local by default. A stronger (possibly cloud) LLM is used only when a request needs it (0019).

Successor to [HARO](../HARO-Project) (`Voice-Home-Assistant`), frozen at tag
`haro-v1-final`. See `docs/lineage.md` for what carries over.

## Status
First slice works without hardware: a hub accepts a device over WebSocket, authenticates it with a
PSK, and loops audio back; a Rust fake device stands in for the ESP32. The firmware compiles
(RAM 20.5 %, flash 72.2 % of the app partition) but has not run on a board yet. Nothing smart is
built: no STT, TTS, LLM, tools or memory vault. Start with `docs/RESUME.md`, then `AGENTS.md` and
`docs/decisions/`.

## Layout (0032)
```
crates/haro-proto/      protocol types (audio header + JSON events)
crates/haro-hub/        hub: one per device
crates/haro-registry/   registry: device → hub mapping, hub config, admin panel
firmware/haro-device/   PlatformIO project for the ESP32
docs/                   decisions, protocol, architecture, resume
```

```sh
cargo test --workspace           # 44 tests, including real WebSocket sessions
scripts/dev-loopback.sh          # hub + fake device, one command, audio comes back

cargo run -p haro-hub      -- hub.toml        # needs crates/haro-hub/hub.example.toml copied
cargo run -p haro-registry -- registry.toml   # panel at http://127.0.0.1:8790/admin
pio run -d firmware/haro-device               # needs include/secrets.h (see .example)
```

Configs and secrets (`hub.toml`, `registry.toml`, `registry.json`, `secrets.h`) are gitignored; every
`*.example.*` file is the template. `registry.json` holds every device PSK: back it up.

## Docs
- `AGENTS.md`: context for AI coding agents (status, conventions, open questions)
- `docs/hardware.md`: hardware inventory and what each board can do
- `docs/architecture.md`: target layout (devices → hub → engines)
- `docs/decisions/`: one file per design decision (ADR style)
- `docs/protocol/device.md`: the device ↔ hub spec both implementations follow
- `docs/RESUME.md`: where to pick up after a break
- `docs/lineage.md`: what comes from HARO and what doesn't

## License
Dual licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option —
the usual Rust convention. In plain terms: anyone may use, change and sell this code, must keep the
copyright notice, and gets no warranty. Apache-2.0 additionally grants an explicit patent license.
