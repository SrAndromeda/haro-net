# 0008: Stereo from one ESP32 and two MAX98357A

- **Status:** Proposed (untested)
- **Date:** 2026-12-03

## Context
Two separate ESP32 speakers would need sample-accurate sync for stereo, which is hard without PSRAM.

## Decision (proposed)
Wire both MAX98357A boards to the **same** I2S bus (BCLK, LRC, DIN) of one ESP32. Set the
channel with each board's SD pin (left / right per the MAX98357A datasheet resistor
values). Stream stereo PCM/MP3 to that single board.

## To validate
- SD-pin resistor values for L and R on the specific breakout boards.
- Whether the WROOM can decode stereo MP3 at the chosen bitrate without PSRAM, or the Mac should send PCM.
