# 0002: Mac mini M4 is the single compute host; AI runs natively

- **Status:** Amended by 0015 (Mac becomes the gateway; inference may move off it)
- **Date:** 2026-12-03

## Context
Available: Mac mini M4, 24 GB unified memory. Other hardware (Orange Pis, ESP32s) cannot
run useful models. Docker on macOS has no access to the Metal GPU.

## Decision
- All AI inference (LLM, vision, STT, embeddings) runs on the Mac, **natively** (Metal).
- Non-AI services (Music Assistant, possibly Navidrome, possibly the agent) may run in Docker.
- The Mac is configured as an always-on server: no sleep, auto restart after power loss, wired network.

## Consequences
- 24 GB is a hard ceiling. Everything loaded at once must fit in ~16 GB (see 0004).
- Native services need their own supervision (launchd or brew services) since Compose won't manage them.
