# 0005: Obsidian: user vault read-only, separate memory vault

- **Status:** Accepted; amended by 0021 (personal vault deferred, memory vault in v1)
- **Date:** 2026-12-03

## Context
The assistant should know what the user writes in Obsidian, but must never damage it.
It also needs persistent memory that the user can inspect and edit.

## Decision
- **User vault:** read-only. Enforced at the OS level (read-only mount / file permissions), not just in code.
- **Memory vault:** separate Obsidian-format vault owned by the agent (Markdown + frontmatter).
  The user can open it in Obsidian to review or fix memories.
- Retrieval approach (full text, embeddings, or both) is still open (AGENTS.md question 7).

## Consequences
- Memory is plain files: diffable, can be put under git, survives any rewrite of the agent.
- Need a schema for memory notes (people, preferences, facts, episodes): to be defined.
