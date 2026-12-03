# 0024: One hub per device (distributed)

- **Status:** Proposed; discovery via central registry (0029)
- **Date:** 2026-12-03
- **Amends:** 0018 (multi-hub deferred)

## Direction
Each device gets its own hub instance. The system is a set of device+hub pairs instead of one
central server. A hub is the same Rust binary everywhere; only config differs (device id, room,
endpoints, memory vault path).

Hubs can run anywhere: several processes on the Mac today, other hosts later.

## Consequences to design for
- **Shared state lives outside every hub:** memory vault (0026), user profiles, configuration.
  Hubs never assume they are the only writer.
- **Concurrent writes to the memory vault:** two hubs may consolidate at once. Needs per-note locking
  or atomic write-then-rename plus `updated` checks. Each hub builds its own search index from the files.
- **Cross-room features need hub-to-hub messages:** "play this in the kitchen too", synced
  multi-room, follow-me music, sessions moving between rooms. Not in v1, but hubs must be
  addressable (stable id + discoverable, e.g. mDNS) so this can be added.
- **Cost:** one STT/LLM endpoint is shared by all hubs (0025), so more hubs don't mean more models.

## Open
- Does a hub ever serve more than one device (e.g. a stereo pair)? Default: one hub, one device.
- Discovery and hub-to-hub protocol: designed when cross-room features arrive.
