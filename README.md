# haro-local (working name)

A fully local home assistant. It runs on a Mac mini and talks to cheap devices around the house.

- **Kitchen assistant and music player** first.
- **Read-only access to the Obsidian vault**, plus **its own vault for memory**.
- **Navidrome** as the music library.
- Grows over time: camera vision, stereo/multi-room audio, more tools.

Nothing leaves the house. No cloud LLM, STT or TTS.

Successor to [HARO](../HARO-Project) (`Voice-Home-Assistant`), frozen at tag
`haro-v1-final`. See `docs/lineage.md` for what carries over.

## Status
Design phase. No code yet. Start with `AGENTS.md`, then `docs/decisions/`.

## Docs
- `AGENTS.md`: context for AI coding agents (status, conventions, open questions)
- `docs/hardware.md`: hardware inventory and what each board can do
- `docs/architecture.md`: target layout
- `docs/decisions/`: one file per design decision (ADR style)
- `docs/lineage.md`: what comes from HARO and what doesn't
