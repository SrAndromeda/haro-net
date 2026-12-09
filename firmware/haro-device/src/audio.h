// I2S plumbing: INMP441 microphone in, MAX98357A amplifier out (0017).
//
// 16 kHz mono PCM16 both ways, 20 ms frames (protocol §3, §4). The microphone delivers 24-bit
// samples in 32-bit slots; we drop the 16 low bits.
#pragma once

#include <Arduino.h>

namespace haro {

// Wiring from HARO's working setup (docs/hardware.md): mic and amp on separate I2S buses.
// GPIO12 is a strapping pin (flash voltage); it works, but remember it if a board misbehaves.
constexpr int kMicSck = 26;
constexpr int kMicWs = 25;
constexpr int kMicSd = 33;

constexpr int kSpkSck = 27;
constexpr int kSpkWs = 14;
constexpr int kSpkDin = 12;

// Choices, not HARO constants: the on-board LED and a button on a free pin (BOOT/GPIO0 is awkward).
constexpr int kLedPin = 2;
constexpr int kButtonPin = 4;

// Starts both I2S ports and the button pin. Logs and continues if one port fails.
bool audio_begin();

// Reads exactly `samples` microphone samples, converted to PCM16. Blocks, so call it once per frame
// from the audio task.
bool mic_read(int16_t* out, size_t samples);

// Playback buffer: the hub paces audio, the device absorbs Wi-Fi jitter here (~500 ms).
constexpr size_t kPlaybackSamples = 8000;

void playback_clear();
void playback_push(const int16_t* samples, size_t count);
size_t playback_available();
// Writes `samples` to the amplifier; missing samples become silence (§4 underrun).
void playback_write(size_t samples);

}  // namespace haro
