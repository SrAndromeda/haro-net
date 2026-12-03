# 0029: Central registry maps devices to hubs; grows into the admin panel

- **Status:** Accepted (bootstrap and config ownership still open)
- **Date:** 2026-12-03
- **Amends:** 0024 (hub discovery via mDNS)

## Context
With one hub per device (0024), something has to tell each device where its hub is. mDNS per hub
was proposed. The user prefers a **central registry**: one small service that holds the device → hub
mapping, so moving or replacing hubs means editing one place. It also gives a natural home
for an **admin panel** to configure and monitor hubs.

## Decision
A **registry** service (Rust, like the hub; runs anywhere, the Mac today).

| Who | Talks to registry | Purpose |
|---|---|---|
| Device | on boot / when it loses its hub | "I am `<device_id>`, where is my hub?" → hub WebSocket URL |
| Hub | on start + periodic heartbeat | "I am `<hub_id>`, at `<url>`, serving `<device_id>`, status …" |
| User | web UI | See devices and hubs, online/offline, edit the mapping |

- **Device id:** derived from the ESP32 MAC (e.g. `haro-a1b2c3`): unique, stable, no setup.
  Name and room are set in the registry, not on the device.
- **The registry is not in the audio or event path.** Devices talk only to their hub (0028).
- **Not a single point of failure for running devices:** the device caches the last hub URL in NVS
  and reconnects there first. The registry is only needed when the mapping changes or the cached
  hub fails. Same for hubs: they keep working if the registry is down.
- Storage: one small file or SQLite (decide at implementation). The registry stays small; the admin
  panel is a layer on top of it.

## Device boot sequence
1. Wi-Fi up.
2. Try cached hub URL → connect. If OK, done.
3. Ask the registry for its hub → cache the answer → connect.
4. Registry unreachable or no mapping → retry with backoff, LED shows "no hub".

## Open
- **How the device finds the registry (bootstrap):** registry URL in device config, or mDNS for the
  registry only (`_haro-registry._tcp`), or both. See protocol doc §2.
- **Does the registry also own hub configuration** (room, endpoints, vault path) pushed to hubs,
  or does each hub keep its own config file and only report status? The first gives one place for
  everything; the second keeps the registry simpler.
- **Admin panel tech:** server-rendered HTML from the Rust registry (e.g. axum + templates + htmx)
  keeps it all Rust and builds as one binary; a separate TS front end is the alternative.
- **Auth for the panel and for registration:** at least a shared key, since editing the mapping redirects audio.
