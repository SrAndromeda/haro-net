# 0006: Music: Navidrome library, Music Assistant for playback

- **Status:** Superseded by 0016 (playback on the device; Navidrome stays the library)
- **Date:** 2026-12-03

## Context
Requirements: kitchen music player, voice-controlled, later stereo and multi-room.
Writing a synced multi-room audio stack ourselves is a big job with little payoff.

## Decision (proposed)
- Navidrome stays the library (Subsonic API).
- Music Assistant **standalone** (Docker, no HA needed) handles players, queues, grouping and sync.
- Players: squeezelite on Orange Pis; HTTP stream or ESPHome media player on WROOMs; AirPlay where available.
- The agent controls Music Assistant through its API (same idea as HARO's Jukebox tools).

## To validate
- Music Assistant standalone API from Python without HA.
- Which WROOM player path works without PSRAM (ESPHome media_player vs Snapcast ESP32 client).
