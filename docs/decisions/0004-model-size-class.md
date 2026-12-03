# 0004: Local model size class 8–14B, 4-bit

- **Status:** Superseded by 0025 (model choice is a deployment detail)
- **Date:** 2026-12-03

## Context
Budget: ~16 GB for all models. Voice needs a quick first token. Prompt processing on a
base M4 is the slow part for long contexts.

## Decision (proposed)
- Chat/tool LLM in the 8–14B range at Q4 (candidates: Qwen3 8B, Qwen3 14B, Gemma 3 12B).
- Consider one vision-language model (e.g. Qwen3-VL 8B) for both chat and camera, so only one model stays loaded.
- STT: Whisper large-v3-turbo with `language=es`.
- Keep prompts short: retrieve snippets, never whole notes.

## To validate
Benchmark on this Mac: tokens/s, time to first token with a ~4k prompt, and Spanish tool-calling reliability.
Runtime candidates: Ollama (installed, 0.40), llama.cpp server, MLX.
