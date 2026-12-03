# 0020: Navidrome is an external, already-deployed service

- **Status:** Accepted; audio path resolved by 0022
- **Date:** 2026-12-03

## Decision
- Navidrome runs on the user's home server, already deployed and managed outside this project.
- The hub reaches it via the Subsonic API (URL + credentials in config). This project never deploys it.

## Open
- Audio path: the hub fetches, decodes and streams to devices (needed for stereo, ducking, multi-room sync),
  or devices stream MP3 directly from Navidrome with an hub-provided URL (simpler, keeps
  playing if the hub dies). Possibly both: direct for single device, hub for groups.
