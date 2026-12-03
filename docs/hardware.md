# Hardware inventory

## Compute host
| Item | Spec | Notes |
|---|---|---|
| Mac mini (Mac16,10) | Apple M4, 10 cores (4P + 6E), **24 GB unified memory**, 228 GB SSD (~79 GB free at setup), macOS 26.0 | Ollama 0.40 installed natively. Docker installed. Must be set to never sleep, restart after power failure, wired Ethernet. |

Rough memory budget (estimates, to be confirmed by benchmark):
| Component | Approx. RAM |
|---|---|
| LLM 14B Q4 (or 8B VL model) | 6–10 GB |
| Whisper large-v3-turbo | ~1.5 GB |
| Embeddings (nomic-embed-text) | <1 GB |
| Piper TTS, openWakeWord, agent, Navidrome bridge | ~1 GB |
| **Total** | **~14–16 GB** (leaves room for macOS) |

Docker on macOS has **no GPU access**, so the LLM, STT and embeddings run natively.

## Satellites and endpoints
| Device | Qty | Spec | Can do | Cannot do |
|---|---|---|---|---|
| ESP32-WROOM-32D | several | Classic ESP32, **no PSRAM**, ~520 KB SRAM | HTTP MP3 stream playback; push-to-talk; continuous mic streaming to the Mac; ESPHome | On-device wake word, AEC, squeezelite-esp32 (needs PSRAM) |
| ESP32-CAM | 1 | ESP32-S + PSRAM + OV2640 (2 MP) | Snapshots, low-fps MJPEG for vision | Much else (pins taken by the camera); weak in low light |
| Orange Pi PC 2 | 1 | Allwinner H5, 4× A53, 1 GB | Voice satellite: USB mic, wake word, software AEC, music client (squeezelite/snapclient) | Any AI model |
| Orange Pi Zero 2 | 1 | Allwinner H616, 4× A53 | Spare satellite or music endpoint | Same as PC 2, less headroom |
| INMP441 mic | 2 sets | I2S MEMS mic | Near-field voice | Far-field across a noisy kitchen |
| MAX98357A amp | 2 sets | I2S mono class-D amp + speaker | Mono each; two on one bus = stereo (L/R via SD pin) | |

## Known working wiring (from HARO, ESP32-WROOM-32D)
```
Mic     INMP441    SCK=GPIO26  WS=GPIO25  SD=GPIO33   L/R → GND (left)  32-bit frames, 16 kHz
Speaker MAX98357A  BCLK=GPIO27 LRC=GPIO14 DIN=GPIO12
```
Mic and amp on separate I2S buses. GPIO12 is a strapping pin (flash voltage); it worked, but keep it in mind if boot problems appear.
Source: `HARO-Project/devices/esp32-voice/esphome/haro-voice.yaml` at tag `haro-v1-final`.

## Wishlist (not owned)
- Far-field kitchen mic with AEC: ReSpeaker Lite, ESP32-S3-Box-3, or a USB conference speakerphone for the Orange Pi PC 2 (cheapest first step).
- ESP32-S3 (with PSRAM) boards to replace WROOMs as voice satellites.
