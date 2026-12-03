# 0015: Mac is the gateway; the LLM sits behind a swappable endpoint

- **Status:** Superseded by 0018
- **Date:** 2026-12-03
- **Amends:** 0002 (Mac as the only compute host)

## Context
Today the Mac mini (24 GB) can host the LLM. With more devices and bigger models it won't have
the room, and the LLM will move to another machine. Devices should not notice.

## Decision
- Devices (Orange Pis) only talk to the **gateway** on the Mac. Never to the LLM host directly.
- The gateway (Rust) owns: device registry and auth, sessions/users, agent loop and tools,
  Obsidian vault (RO), memory vault, Navidrome access, and routing to inference.
- Inference is reached over **HTTP through a configurable URL** (OpenAI-compatible
  chat/tool-calling API). Today it's local (Ollama/llama.cpp on the Mac). Tomorrow it's an external host.
  Moving it is a config change.
- STT and TTS sit behind the same kind of interface, so they can stay on the Mac or move too.

## Consequences
- "Fully local" (0003) still holds if the external host is on the LAN. If it means a cloud
  provider, 0003 needs revisiting. **Open: what "externalized" means here.**
- Model choice (0004) becomes a property of whatever host serves the endpoint.
