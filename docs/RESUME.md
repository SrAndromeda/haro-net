# Resume here

Checkpoint written **2026-12-09**, end of the second design session. Still no code; the protocol and
registry are fully specified. Repo: `/Users/jorge/Documents/OwnProjects/haro-net` (local only, no
remote).

## Where things stand

haro-net is a home assistant made of:
```
ESP32 device (C++, Wi-Fi, USB power)  ──WebSocket──▶  its own hub (Rust)  ──▶ engines (Ollama, OpenRouter, Whisper, Piper…)
        │                                                 │                └─▶ Navidrome (external)
        └── "where is my hub?" ──▶ REGISTRY (Rust+htmx) ◀── heartbeat       └─▶ memory vault (folder on the Mac)
                                      └── admin panel
```

Design is **closed for v1**:
- Devices: ESP32 alone, Wi-Fi, USB power; WROOM-32D prototype, S3 later (0017); C++ firmware (0012).
- Hub and registry in Rust (0010); one hub per device (0024); engines are config (0025).
- Tiers: rules → local LLM with `escalate` → strong LLM (0019).
- Music: Navidrome external, hub streams PCM (0020, 0022).
- Memory vault: atomic typed notes, hybrid search, consolidation (0023); path is a hub parameter
  (0026); open to all tiers in v1 (0021). Deferred: Home Assistant, camera, personal vault (0027).
- Transport: one WebSocket, binary audio + JSON events, `ws://` on the LAN (0028).
- Registry: one central service, device caches its hub; grows into the admin panel (0029).
  Bootstrap = **saved URL, no mDNS**; **registry owns hub config**; panel = **axum + Askama + htmx**;
  auth = admin key + per-hub key; enrollment = TOFU confirmed in the panel (0030).
- Device auth: **per-device PSK, HMAC-SHA256 challenge-response**; `wss://` with a **pinned hub cert**
  in v2; key pairs/mTLS rejected for now with the ESP32 cost table (0031).
- **Protocol spec complete**: `docs/protocol/device.md` §1–§7 (handshake, 12-byte audio header,
  event tables, close codes and backoff, half-duplex mic because the WROOM has no AEC).

## Pick up exactly here

Build order for the first slice:

1. **Folders** — `firmware/` (PlatformIO, `haro-device`), `hub/` (cargo, `haro-hub`),
   `registry/` (cargo, `haro-registry`). Workspace decision needed: three crates in one cargo
   workspace (`hub/` + `registry/` sharing a `protocol` crate for the JSON types) or two repos.
2. ~~**A `proto` crate**~~ **done**: `haro-proto` has the §4 codec and §3/§5 serde types with
   spec-exact tests. Next: the hub side of the handshake and a fake device.
3. **Fake device → real hub**: a Rust (or Python) test client that does `challenge`/`auth`/`ready`
   and streams a WAV up; the hub logs frames and echoes them back. Validates the spec before any
   hardware.
4. **Real hub → fake hub on the device side**: firmware connects, handshakes, sends mic frames,
   prints what comes back down (I2S playback after that). Reuse HARO's I2S code from `HARO-Project`
   tag `haro-v1-final`.
5. Loopback end to end, then STT → rules → TTS.

Hardware needed first: WROOM-32D + INMP441 + MAX98357A + speaker, per `docs/hardware.md`.

## Not urgent, don't forget
- HARO: tag `haro-v1-final` is local only. Never push HARO's local branch `devices/esp32-voice`
  (commit `8356c95` contains the Wi-Fi password).
- Tier-2 provider: user exploring; OpenRouter is the default.
- Benchmark a tier-1 model on Ollama (Spanish tool calling + `escalate`) before building the agent loop.
- Registry holds the only copy of the mapping and the PSKs → back it up once it exists.
