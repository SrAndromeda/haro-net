# 0014: ESP32 ↔ Orange Pi link: USB serial

- **Status:** Superseded by 0017
- **Date:** 2026-12-03

## Context
The classic ESP32 has no native USB. Dev boards include a USB-UART bridge chip
(CP2102 ≈ 1 Mbaud, CP2102N ≈ 3 Mbaud, CH340 ≈ 2 Mbaud). One USB cable gives 5 V power and
data, and the Pi sees it as `/dev/ttyUSB0`.

Bandwidth needed (16-bit PCM, raw):
| Stream | Rate | Bytes/s |
|---|---|---|
| Mic uplink, 16 kHz mono | 256 kbps | 32 KB/s |
| Speaker downlink, 22.05 kHz mono | 353 kbps | 44 KB/s |
| Speaker downlink, 44.1 kHz stereo | 1.41 Mbps | 176 KB/s |

UART 8N1 carries baud/10 bytes per second in each direction (full duplex).

## Decision (proposed)
- One **USB cable** from the Pi to the ESP32 board: power and serial data.
- Framed binary protocol: COBS framing + type byte + sequence + CRC16. Frame types: mic audio,
  speaker audio, button event, LED command, control (volume, mute, sample rate), heartbeat.
- Mic always streams 16 kHz mono to the Pi (the Pi runs wake word, see 0016).
- Speaker: start with mono 22.05/24 kHz (fits any bridge). Stereo 44.1 kHz needs ≥ 2 Mbaud
  (CP2102N ideal), or IMA-ADPCM (4:1) on the wire.
- The spec lives in `docs/protocol/esp32-link.md` (to write). It's implemented in C++ (ESP32) and Rust (Pi).

## Alternatives considered
- **Direct UART on GPIO pins** (Pi header ↔ ESP32 UART, 3.3 V both): no USB bridge cap, several Mbaud, but power needs separate wiring. Keep as plan B.
- **SPI** (Pi master): fastest, but more complex on both sides. Only if serial is not enough.
- **No ESP32, Pi does audio itself** (USB sound card or Pi I2S): fewer parts. Rejected for now because
  the ESP32 already drives this mic and amp reliably and keeps real-time I/O off Linux. Revisit if the link causes trouble.

## To validate
- Which USB-UART chip the WROOM-32D boards actually have (`ioreg -p IOUSB` / `lsusb` when plugged in).
- Sustained full duplex at the chosen baud without dropouts. Size of the ESP32 jitter buffer.
