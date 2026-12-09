# 0033: Registry storage and panel rendering

- **Status:** Accepted
- **Date:** 2026-12-09
- **Amends:** 0030 (storage left open; panel tech was "axum + Askama + htmx")

## Context
0030 settled the registry's role, APIs and auth but left the storage engine open and named Askama +
htmx for the panel. Implementing it showed two things:

1. The whole registry state is a few dozen devices and hubs. It fits in memory and is rewritten only
   when a human edits something.
2. The panel is four tables and a form per row. Templating is `format!`; the only interactivity that
   mattered (one form per row, confirm on delete) is native HTML behaviour.

## Decision
- **Storage: one JSON file, rewritten atomically** (temp file + `rename`) on every mutation, guarded
  by a `tokio::sync::Mutex` in-process. The file holds devices, their PSKs and the mapping; hubs are
  seeded from the TOML config on start. `config_version` bumps on every write, so hubs can tell when
  to re-read.
  SQLite is the drop-in replacement if the file ever gets big or needs concurrent writers; the API
  would not change.
- **Panel: server-rendered HTML built with `format!`, plain `POST` forms, no JS required.** Rows use
  one `<form>` per row referenced by the `form` attribute, so the markup stays valid across table
  cells. Styling is an inline stylesheet; no build step, no vendored assets.
- **Askama and htmx stay on the table** but are not a v1 dependency: they buy nothing until partial
  updates or layouts appear. Revisit when the panel grows a second page (hub config editor).

## Why not SQLite now
It adds a native dependency and a migration story for data that is edited by hand a few times a
month. The atomic-write pattern is already the only thing needed for crash safety (0030: the registry
holds the only copy of the mapping and the PSKs, so it must never be half-written).

## Consequences
- `registry.json` is a secret: it contains every device PSK. It is gitignored and must be backed up
  (losing it means re-enrolling every device).
- Deleting a device is durable and revokes its PSK, as 0030 requires.
- The panel works with no JavaScript; adding htmx later is additive.

## Revisit if
Two registries share state, the file exceeds a megabyte, or the panel needs live updates.
