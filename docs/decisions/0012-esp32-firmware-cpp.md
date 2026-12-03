# 0012: ESP32 firmware in C++ (Arduino on ESP-IDF, PlatformIO)

- **Status:** Accepted
- **Date:** 2026-12-03
- **Amends:** 0010 (ESP32 row)

## Context
esp-rs works on the classic ESP32, but the community is small, I2S/camera examples are
scarce, and the Xtensa toolchain is a separate install. The ESP32 tier is thin
(stream mic PCM, play PCM, camera snapshots) so there is little Rust logic to gain. HARO's
mic and speaker tests already ran in C++/Arduino on this exact hardware.

## Decision
- ESP32 firmware (WROOM-32D audio nodes, ESP32-CAM) is written in **C++** with the
  **Arduino framework on top of ESP-IDF**, built with **PlatformIO**.
- Drop down to raw ESP-IDF APIs (I2S driver, `esp_camera`) where Arduino wrappers fall short.
- Rust remains the language for the Orange Pi hub and the Mac brain.

## Consequences
- Starting point: HARO `devices/esp32-voice/firmware/` at tag `haro-v1-final`
  (`test_mic.cpp`, `test_speaker.cpp`, `audio_input/output.cpp`). Drop its MQTT layer and replace it with the hub protocol.
- The ESP32 ↔ hub wire protocol must be simple and documented in one place, since two languages implement it.
- To check at setup: which Arduino-ESP32 core version PlatformIO gives us (the official
  `espressif32` platform lagged on core 3.x; the community `pioarduino` platform tracks it).
