# 0003: Fully local

- **Status:** Amended by 0019 (local by default; cloud LLM only on escalation)
- **Date:** 2026-12-03

## Context
The assistant will read the user's personal Obsidian vault and keep personal memory.

## Decision
No cloud LLM, STT, TTS or embedding services. Data and inference stay on the LAN.
Optional internet tools (e.g. web search) may be added later as explicit tools, never as the core.

## Consequences
- Quality is capped by what an 8–14B model can do; design tools and prompts for small models
  (few, well-described tools; short retrieved context).
