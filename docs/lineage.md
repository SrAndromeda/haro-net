# Lineage from HARO

HARO repo: `../HARO-Project` (GitHub `SrAndromeda/Voice-Home-Assistant`).
Frozen at tag **`haro-v1-final`** (= `integration/haro-next` @ `6ab5743`, 2026-09-18).
The tag is local only until pushed. The tagged commits do not contain secrets; the
local branch `devices/esp32-voice` (commit `8356c95`) does, so never push that branch.

## Worth carrying over (as ideas or code)
| From HARO | Where (at the tag) | Use here |
|---|---|---|
| Navidrome tool | `plugins/tools/navidrome/` | Subsonic API calls, search/play logic |
| Jukebox via Music Assistant | `server/.../Plugins/HomeAssistant/JukeboxPlugin.cs` | Tool shape (play/move/queue). Its payloads were never verified |
| User/session model | `docs/architecture/user-sessions.md` | Stateless vs personal mode, per-user sessions, LLM-driven identification |
| Session compaction | `server/` (ConversationService) | Summary-then-trim approach |
| Tool-call logging | `server/` | Log every tool call; essential for debugging local models |
| ESPHome audio config | `devices/esp32-voice/esphome/haro-voice.yaml` | Pins and I2S settings for WROOM + INMP441 + MAX98357A |
| Push-to-talk firmware | `devices/esp32-voice/firmware/` | Fallback if ESPHome-without-HA doesn't work |
| Android PTT client | `android/` | Possible remote client later |

## Left behind
- Home Assistant as the audio pipeline (HA Assist), unless HA comes back (open question 1).
- Cloud LLM / STT / TTS providers.
- MQTT audio transport.
- C# / Semantic Kernel (pending open question 2).
