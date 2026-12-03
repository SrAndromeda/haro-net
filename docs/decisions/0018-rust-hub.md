# 0018: The hub: Rust server, location-agnostic, devices connect to it

- **Status:** Accepted; multi-hub direction in 0024
- **Date:** 2026-12-03
- **Supersedes:** 0015 (Mac as gateway)

## Decision
- The **hub** is a Rust server. It runs on any machine: the Mac mini today, the
  TrueNAS server or an Orange Pi tomorrow. No Mac-specific dependencies in the hub itself.
- Devices connect only to a hub. The hub does everything with intelligence:
  - device sessions and audio streams (wake word for boards without it, VAD, ducking),
  - STT and TTS (local engines or remote endpoints, behind a trait),
  - routing to LLMs (0019), agent loop and tools,
  - Obsidian vault (read-only) and memory vault (0005),
  - music: Navidrome client (0020), streaming to devices, stereo, grouping,
  - timers, alarms, room state.
- Heavy engines (LLM, STT) are **reached via endpoints**, not linked in, so the hub can
  stay small and move hosts.

## Deferred: multiple hubs
Several hubs may exist. To discuss later:
- How a device finds its hub (mDNS / configured URL / fallback list).
- What is shared between hubs (users, memory vault, music state) and how.
- Whether one hub talks to another (e.g. "play this in the living room" when that room is on another hub).

Design now so this stays possible: keep shared state (users, memory) in files or a store the hub
reaches by path/URL, not in hub process memory.
