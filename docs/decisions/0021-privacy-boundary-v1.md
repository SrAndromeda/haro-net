# 0021: Privacy boundary v1: memory vault only, personal vault deferred

- **Status:** Accepted
- **Date:** 2026-12-03
- **Amends:** 0005 (Obsidian vaults), 0019 (tiered handling, privacy question)

## Decision
- **Memory vault (the agent's own):** available to every tier, **including a cloud tier 2**.
- **Personal Obsidian vault:** **not integrated** in this iteration. No tool reads it, so it can't
  leak to any tier. It comes back in a later iteration with its own privacy rules.
- Tools are the same for every tier. No per-tier tool filtering in v1.

## Consequences
- Anything the agent writes to its memory (preferences, notes about people, things said to it) may
  be sent to the cloud provider when a request escalates. The user knows this; the memory vault is
  plain Markdown, so it can be reviewed and edited in Obsidian at any time.
- Keep the hub's tool registry able to tag tools/data as `local_only` later, so the personal vault
  can be added without redesign (e.g. only tiers 0–1 may call it).
- Escalations stay logged (0019) so it's always possible to see what went to the cloud.
