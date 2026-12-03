# 0026: Memory vault location is a hub parameter

- **Status:** Accepted
- **Date:** 2026-12-03
- **Details for:** 0023

## Decision
- The hub reads the vault path from config (`memory.vault_path`, overridable by env).
- v1: a folder on the Mac under the current user's home (e.g. `~/haro-net/memory`). All hub
  instances on the Mac point to the same folder.
- One vault for now (single user). Per-user scoping comes with multi-user support.

## Later
Hubs on other hosts need to reach the vault: a network share (SMB/NFS) mounted at that path,
or a small memory service. Kept open; the path parameter works with both.
