# Resume here

Checkpoint written **2026-12-03**, at the end of the first design session. No code yet;
everything is in docs. Repo: `/Users/jorge/Documents/OwnProjects/haro-net` (local only, no remote).
Git tag: `checkpoint-2026-12-03`.

## Where things stand

haro-net is a home assistant made of:
```
ESP32 device (C++, Wi-Fi, USB power)  ──WebSocket──▶  its own hub (Rust)  ──▶ engines (Ollama, OpenRouter, Whisper, Piper…)
        │                                                 │                └─▶ Navidrome (external)
        └── "where is my hub?" ──▶ REGISTRY (Rust) ◀── heartbeat            └─▶ memory vault (folder on the Mac)
                                      └── admin panel
```

Settled (see `AGENTS.md` table and `docs/decisions/`):
- Devices: ESP32 alone, Wi-Fi, USB power. WROOM-32D prototype, ESP32-S3 later (0017).
- Firmware in C++ (0012); hub and registry in Rust (0010).
- One hub per device, runs anywhere (0018, 0024).
- Tiered handling: rules → local LLM with `escalate` tool → strong LLM (0019).
- Providers are config only; defaults Ollama (tier 1) and OpenRouter (tier 2) (0025).
- Music: Navidrome external, hub streams PCM to the device (0020, 0022).
- Memory vault: LLM-oriented atomic notes, hybrid search, consolidation (0023); path is a hub parameter (0026).
- Privacy v1: memory vault open to all tiers; personal vault deferred (0021).
- Deferred: Home Assistant (as a tool), camera per device, personal vault (0027).
- Protocol: one WebSocket per device, binary audio + JSON events (0028).
- Discovery: central registry maps device → hub; device caches its hub; grows into the admin panel (0029).

## Pick up exactly here

Four registry questions were asked and **not answered yet** (my suggestion in brackets):
1. How the device finds the registry: saved URL, mDNS, or both? [both: saved URL, mDNS as fallback]
2. Does the registry hold all hub configuration (hubs fetch and cache it), or do hubs keep their own files? [registry holds it]
3. Admin panel tech: server-rendered from the Rust registry (axum + templates + htmx) or a separate TS app? [Rust + htmx]
4. Security: admin key for the panel and hub registration; devices keyless in v1? [yes]

Then continue the protocol (`docs/protocol/device.md`), in this order:
1. Handshake and device identity (§3)
2. Audio frames: format per direction, header, pacing, buffering (§4)
3. Events (JSON): buttons, listen state, LEDs, volume, stop/flush, timers, errors (§5)
4. Failure and reconnection (§6)

After the protocol: first build slice (WROOM streams mic to a minimal hub and plays back what it sends,
reusing HARO's I2S code from `HARO-Project` tag `haro-v1-final`).

## Not urgent, don't forget
- HARO: tag `haro-v1-final` is local only. Never push HARO's local branch `devices/esp32-voice`
  (commit `8356c95` contains the Wi-Fi password).
- Tier-2 provider: user exploring; OpenRouter is the default.
- Benchmark a tier-1 model on Ollama (Spanish tool calling + `escalate`) before building the agent loop.
