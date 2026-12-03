# 0025: Engines are provider-agnostic; Ollama and OpenRouter are just defaults

- **Status:** Accepted
- **Date:** 2026-12-03
- **Amends:** 0004 (model size), 0019 (tiered handling)

## Decision
The hub talks to every engine through a **trait** chosen by **config**. No provider shows up in design
or core code. Changing provider or model must not change behaviour, only quality and latency.

| Engine | Trait | v1 default | Must also allow |
|---|---|---|---|
| Tier 1 LLM | `ChatModel` (messages + tools → reply/tool calls) | Ollama on the Mac | llama.cpp server, mistral.rs, LM Studio, any OpenAI-compatible API |
| Tier 2 LLM | `ChatModel` | OpenRouter | OpenAI, Anthropic, Groq, a LAN host… |
| Embeddings | `Embedder` | Ollama (multilingual model) | any OpenAI-compatible `/embeddings` |
| STT | `Transcriber` | Whisper (local, chosen at implementation) | any HTTP STT |
| TTS | `Synthesizer` | Piper (local) | any HTTP TTS |

- The first implementation is an **OpenAI-compatible HTTP client**. Ollama, OpenRouter, llama.cpp,
  LM Studio and most providers speak it, so one adapter covers most cases. Native adapters
  (e.g. Anthropic) are added only when needed.
- Config per tier: `base_url`, `model`, `api_key` (from env/secrets), timeouts, and optional
  provider-specific extras passed through untouched.
- The hub only depends on capabilities, never on names: tool calling, streaming, context size.
  If an engine lacks a capability the hub needs, startup fails with a clear error.
- Tests run against a stub OpenAI-shaped server (as HARO did), so no real provider is needed in CI.

## Consequences
- Model choice (0004) is a deployment detail, benchmarked but not designed for.
- Provider quirks (tool-call formats, streaming chunks) are contained in the adapter.
