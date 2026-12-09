# 0030: Registry bootstrap, hub config ownership, admin panel and auth

- **Status:** Accepted
- **Date:** 2026-12-09
- **Closes:** the four open questions of 0029

## Context
0029 settled that a central registry holds the device → hub mapping and grows into the admin panel,
but left four things open: how a device finds the registry, whether the registry owns hub
configuration, the panel's technology, and how any of it is authenticated.

Constraints: devices are cheap ESP32s with no display and no keyboard; hubs already work without the
registry (0029); the user runs everything on the home LAN today.

## Decision

### 1. The device finds the registry by a saved URL (no mDNS)
The registry URL is part of the firmware configuration written at provisioning time (NVS), together
with the Wi-Fi credentials. No mDNS: it adds a responder on the device and a lookup path in the
firmware for a value that changes ~never.
The *hub* URL is still cached in NVS and tried first (0029); the registry is only consulted when that
fails, so the registry URL is a rarely used fallback, not a boot dependency.

### 2. The registry owns hub configuration
Hubs fetch and cache their configuration from the registry and keep working if the registry is down.

| Data | Where | Who writes |
|---|---|---|
| Device → hub mapping, device name/room, device PSK | registry | admin panel (and enrollment) |
| Hub config: which devices it serves, room, engine endpoints + models, vault path, audio prefs | registry | admin panel |
| Hub **runtime** state: online/offline, last heartbeat, version, connected devices | registry (reported) | hub heartbeat |

- The registry is the source of truth for config; the hub persists the last good copy on disk and
  re-applies it on boot.
- The heartbeat response carries the desired config plus a `config_version`. The hub re-reads the
  config only when the version changes.
- Editing config in the panel never goes through the audio path; it doesn't disturb a running session.

### 3. Admin panel: server-rendered Rust (axum + Askama + htmx)
One binary: the registry serves both the JSON APIs and the HTML panel. Server-rendered pages with
htmx for partial updates; no separate TS build, no SPA, no JS toolchain.
The panel does: list devices and hubs with live status, rename device/room, move a device to another
hub, delete a device (forces re-enrollment), edit hub config, view hub logs summary.

### 4. Auth
| Actor | Auth |
|---|---|
| Admin (panel + config APIs) | shared admin key, exchanged for a session cookie; panel behind `/admin` |
| Hub (heartbeat, config fetch) | per-hub key issued by the registry, in the hub's config file |
| Device (registry lookup, enrollment) | no key needed to *read* its hub URL; enrollment is trust-on-first-use (see below) |
| Device ↔ hub session | per-device PSK, HMAC-SHA256 challenge-response (0031) |

- The admin key is a secret in a gitignored file / env var; the panel refuses to start without one.
- LAN-only for v1: HTTP, no TLS, no certificates. If it ever leaves the LAN, it goes behind a reverse
  proxy with TLS (the registry then needs no change beyond trusting `X-Forwarded-*`).

**Enrollment (TOFU + panel confirmation):** a factory-fresh device POSTs its `device_id` to the
registry and receives a PSK + its hub URL; it stores both in NVS. The panel shows the new device as
*pending* until the user names it and puts it in a room. Re-enrollment of a known `device_id` is
refused — the user deletes the entry in the panel first (that also rotates the PSK).
Risk accepted: another host on the LAN could enroll a spoofed id during the pending window. It is a
home LAN, the panel is the guard, and deleting the entry revokes access.

### API sketch (registry, HTTP/JSON)
```
POST /api/v1/enroll                  {device_id, fw}           → {psk, hub:{url, hub_id}} | 409
GET  /api/v1/devices/{id}/hub                                   → {url, hub_id, name, room} | 404
POST /api/v1/hubs/{hub_id}/heartbeat {status, version, devices} → {config, config_version}
GET  /admin/...                      panel (session cookie)
```
No secrets are ever returned by `GET .../hub`; the PSK is only ever delivered once, at enrollment.

## Implementation (2026-12-09)
`crates/haro-registry` serves the APIs and the panel; `crates/haro-hub/src/heartbeat.rs` posts the
heartbeat every `heartbeat_secs`, and applies the returned config when `config_version` advances
(devices appear/disappear without a restart). A test (`crates/haro-hub/tests/registry_config.rs`)
runs registry → hub → device end to end: the hub starts with no devices and only becomes able to
authenticate the device after the first heartbeat.

## Alternatives rejected
| Option | Why not |
|---|---|
| mDNS for the registry (or for hubs) | Extra responder and code path for a URL that changes ~never; saving it costs nothing |
| Each hub keeps its own config file, registry only reports status | Two places to edit; moving a device means editing hub files; the panel would be read-only |
| Separate TS/React panel | A second toolchain and a second deployable to render four tables |
| Full passkey/TLS auth between devices and registry | The registry is not in the audio path and the LAN is WPA2; the PSK handshake covers device ↔ hub (0031) |
| Static API tokens for everything | Same as the above; adds per-device provisioning steps with no threat model behind it |

## Consequences
- The panel and the mapping are one service; losing it means no *new* devices or config edits, never
  a dead room.
- Secrets: `admin.key`, `hubs/<id>.key` (registry side), per-device PSKs (registry + device NVS).
- The registry needs persistent storage: SQLite (one file) or a JSON file rewritten atomically.
  Decide at implementation; the schema is three tables (devices, hubs, hub_config).
- Backups matter more now: it holds the only copy of the mapping and the PSKs.

## Revisit if
The registry must be reachable from outside the LAN (then TLS + real auth), or a second home/site
appears (then per-site registry, or the registry becomes a shared service).
