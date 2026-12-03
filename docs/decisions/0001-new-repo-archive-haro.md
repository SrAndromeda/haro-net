# 0001: New repo; HARO frozen

- **Status:** Accepted
- **Date:** 2026-12-03

## Context
HARO was built around a TrueNAS server without a GPU, cloud/Ollama LLMs, MQTT, and later
Home Assistant as the audio pipeline. The new goal (fully local on a Mac mini,
Obsidian knowledge and memory, kitchen music assistant) changes the host, the
transport and possibly the language. Reshaping HARO in place would mix two designs.

## Decision
- Start a fresh repo `haro-local` (working name) next to `HARO-Project`.
- Freeze HARO with the annotated tag `haro-v1-final` on `integration/haro-next` (`6ab5743`).
- Reuse HARO by reference (`docs/lineage.md`), copying code only when needed.

## Consequences
- HARO stays intact and recoverable. Whether to push the tag or merge to HARO `main` is still the user's choice.
- Never push HARO's local branch `devices/esp32-voice` (commit `8356c95` holds a Wi-Fi password).

## Update 2026-12-03
Project named **haro-net**. The repo folder was renamed from `haro-local` to `haro-net`.
