# 0019: Tiered command handling: rules → local LLM → strong LLM (maybe cloud)

- **Status:** Accepted; privacy boundary set by 0021
- **Date:** 2026-12-03
- **Amends:** 0003 (fully local), 0004 (model size)

## Decision (proposed)
Each utterance goes through tiers. It stops at the first one that can handle it:

| Tier | What | Latency | Examples |
|---|---|---|---|
| 0. Rules | Pattern/grammar match on the transcript in the hub, no LLM | ~0 | "pausa", "siguiente", "sube el volumen", "temporizador de 5 minutos" |
| 1. Local LLM | Small model (≈ 3–8B) with the hub's tools. It answers, or calls `escalate` | ~1–3 s | "pon jazz en la cocina", "¿qué tengo apuntado para la compra?" |
| 2. Strong LLM | Larger model, on the LAN or a **cloud provider**, same tools | variable | Multi-step reasoning, long Obsidian research, open questions |

- The hub executes all tools. The LLMs only see tool results.
- Every LLM is behind an OpenAI-compatible endpoint plus config (URL, model, key). Swapping providers is a config change.
- Escalation is logged (which tier answered, why), to tune the rules and the prompts.
- While waiting on tier 2, the device can play a short "un momento" clip.

## Consequences
- 0003 "fully local" becomes **local by default, cloud only on escalation**.
- **Privacy boundary needed (open):** if tier 2 is cloud, any tool result it requests (Obsidian
  notes, memory, user profile) leaves the house. Options: a cloud tier with a reduced tool set,
  marking vault folders as never-cloud, asking the user before escalating, or a LAN-only tier 2.
- 0004 shifts: the local model can be smaller (it triages and handles simple tools) and leaves memory for STT.

## To validate
- How reliably a small local model decides to escalate vs. tries and fails (benchmark with Spanish prompts).
- ~~Classifier vs tool~~: decided: the local model gets an **`escalate` tool** (reason + optional
  summary of what it knows so far). The hub then reruns the request on tier 2 with the same tools.

## Tier 2 default (see 0025: providers are config, not design)
**OpenRouter**: one OpenAI-compatible endpoint giving access to many models and providers, so trying
options is a config change. The user is still exploring. Check its data/retention settings before
memory content (0021) is sent through it.
