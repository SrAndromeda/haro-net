# 0032: One repo, cargo workspace, firmware in `firmware/`

- **Status:** Accepted
- **Date:** 2026-12-09
- **Repo:** https://github.com/SrAndromeda/haro-net

## Context
Three moving parts (device firmware in C++, hub, registry) that must agree on one wire protocol
(`docs/protocol/device.md`). The protocol changes while both sides are being written, so the fastest
loop is a single commit that touches the spec, the hub and the firmware together. Devices are flashed
by hand from a laptop, so there is nothing to deploy independently yet.

## Decision
```
haro-net/
├── Cargo.toml                  workspace: resolver 3, edition 2024, shared deps in [workspace.dependencies]
├── crates/
│   ├── haro-proto/             protocol types: audio header codec + JSON events (§3, §4, §5)
│   ├── haro-hub/               binary: one hub per device (0018, 0024)
│   └── haro-registry/          binary: mapping, hub config, admin panel (0029, 0030)
├── firmware/
│   └── haro-device/            PlatformIO project (0012, 0017)
├── docs/                       decisions, protocol, architecture, RESUME
└── secrets.*                   gitignored (Wi-Fi, admin key, PSKs); `secrets.*.example` committed
```

- **`haro-proto` is the contract.** The hub and the registry share it; the firmware mirrors it by
  hand and `docs/protocol/device.md` stays the source of truth. No generated code from the Rust side
  in v1 (the firmware is small and hand-written, and codegen would add a build step to a project that
  builds with `pio run`).
- **Hub and registry are two binaries, not one service with modes.** They have different lifecycles
  (one hub per device vs one registry per home) and the registry must keep working when a hub is
  down (0024, 0030). Sharing `haro-proto` is enough coupling.
- **Firmware stays inside the same repo but outside the cargo workspace.** PlatformIO has its own
  toolchain; a `firmware/` directory keeps the protocol diff visible in one place.
- **`main` only**, no long-lived branches. Commits are conventional (`docs:`, `feat:`, `fix:`).
  Tags mark checkpoints (`checkpoint-YYYY-MM-DD`).
- `Cargo.lock` is committed (binaries, not a library).

## Alternatives rejected
| Option | Why not |
|---|---|
| Separate repos per component | The protocol moves daily right now; every change would be a triple commit plus version pins |
| One binary with `hub` and `registry` modes | Different lifecycles and failure domains; 0030's heartbeat/config APIs are the interface |
| TypeScript/other for the registry | 0010: Rust for our own code; the panel is server-rendered (0030) |
| Generating the C++ protocol types from Rust | Extra codegen step and a template language for ~150 lines of structs; revisit if the protocol grows |

## Consequences
- `cargo build --workspace` builds both servers; `pio run -d firmware/haro-device` builds the firmware.
- A protocol change is one PR: spec + `haro-proto` + hub + firmware.
- The registry binary also depends on `haro-proto` (device ids, shared event names) without pulling in
  audio code.

## Revisit if
The firmware needs a real CI matrix (multiple boards), or a component gets its own release cadence.
Splitting later is mechanical: `git filter-repo` per directory, keeping `haro-proto` as a published
crate or a git dependency.
