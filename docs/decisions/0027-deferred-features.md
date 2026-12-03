# 0027: Deferred features: Home Assistant, camera, personal vault

- **Status:** Accepted
- **Date:** 2026-12-03

| Feature | Decision | When it comes back |
|---|---|---|
| **Home Assistant** | Not part of the core. Will be a **tool** in the hub (HA REST/WebSocket API) for lights etc. | Later iteration |
| **Camera** | Ideal: a camera per device. Left out of v1 (extra hardware, power, bandwidth, vision model). ESP32-CAM stays a spare. | Later iteration |
| **Personal Obsidian vault** | Not integrated (0021) | Later iteration, with its own privacy rules |

The hub's tool registry must make adding a tool a local change (one module + config), so these
can be added without touching the core.
