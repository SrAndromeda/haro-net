# 0023: Memory vault designed for the LLM, not for human reading

- **Status:** Accepted
- **Date:** 2026-12-03
- **Details for:** 0005, 0021

## Context
The user won't usually read the memory vault. The goal is precise recall by a small local model
(tier 1) as well as tier 2. Small models fail in predictable ways: they miss facts phrased
differently, get confused by duplicates or contradictions, and choke on long noisy context.
The design targets each of these.

## Decision

### Storage: files are the truth
- Markdown files with YAML frontmatter, in a folder (still openable in Obsidian if ever needed).
- Every index (full text, vectors) is **derived** and can be rebuilt from the files. Losing
  the index loses nothing. Easy to share between hubs later (0018).

### Atomic, typed notes
One fact or entity per note, so retrieval returns exactly what's needed:
```
---
id: pref-jorge-musica-cocina        # stable slug, also used for links
type: preference                    # person | preference | fact | routine | event | device | place
subject: jorge                      # who/what it's about
tags: [musica, cocina]
created: 2026-12-03T10:15:00+01:00
updated: 2026-12-03T10:15:00+01:00
source: conversation                # conversation | consolidation | user_explicit
confidence: high                    # high | medium | low
supersedes: []                      # ids this note replaced
status: active                      # active | superseded
---
Le gusta escuchar jazz tranquilo mientras cocina, sobre todo por la mañana.
Relacionado: [[person-jorge]]
```
Folders by type: `people/`, `preferences/`, `facts/`, `routines/`, `events/YYYY/`, `places/`, `devices/`.

### Changes supersede, never overwrite silently
When a fact changes, the new note sets `supersedes`, and the old one becomes `status: superseded`.
Search returns only active notes by default, so the model never sees two contradicting facts.
History stays available.

### Three layers of recall
| Layer | What | How it reaches the model |
|---|---|---|
| **Core profile** | One small note per user (≤ ~300 tokens): name, household, key preferences | Always in the system prompt for that user |
| **Relevant notes** | Atomic notes matching the request | Auto-retrieved before the LLM call (top-k, short) **and** available via `memory_search` |
| **Episodes** | One summary per session/day in `events/` | Searchable only. Never loaded wholesale |

### Retrieval: hybrid search
- **Full text** (BM25 via `tantivy`) catches names, exact words and titles.
- **Embeddings** (multilingual model, e.g. `bge-m3` or `multilingual-e5`, through the same endpoint
  abstraction as the LLMs) catch paraphrases ("mi hija" ↔ the daughter's name, "cenar" ↔ "comida de la noche").
- Results merged by reciprocal rank fusion, filtered to `status: active`, top-k small (≈ 5).
- Embedding model choice and size: validate with the tier-1 benchmark.

### Writing
- **Explicit:** tools `memory_search`, `memory_read`, `memory_upsert` (by `id`; the tool searches for
  near-duplicates first and updates instead of creating), `memory_forget` (sets superseded, doesn't delete).
- **Consolidation:** after a session ends, a background job (tier 1, or tier 2 if needed) extracts
  durable facts from the transcript, upserts notes, writes the episode summary and refreshes the core profile.
  Agents forget to save things mid-conversation; this catches them.

## Consequences
- More moving parts than "one big notes file", but each guards against a known small-model failure.
- Memory content may go to tier 2 (0021). The `confidence` and `source` fields let the hub be careful,
  for example by not stating low-confidence facts as certain.
- Open detail: where the vault lives (on the hub host now; shared location when multi-hub arrives).
