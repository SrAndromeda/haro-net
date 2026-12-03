# haro-net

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
Design phase. No code yet. Start with `docs/RESUME.md`, then `AGENTS.md` and `docs/decisions/`.

## Docs
- `AGENTS.md`: context for AI coding agents (status, conventions, open questions)
- `docs/hardware.md`: hardware inventory and what each board can do
- `docs/architecture.md`: target layout (devices → hub → engines)
- `docs/decisions/`: one file per design decision (ADR style)
- `docs/lineage.md`: what comes from HARO and what doesn't
