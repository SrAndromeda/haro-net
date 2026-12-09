// I2S plumbing: INMP441 microphone in, MAX98357A amplifier out (0017).
//
// 16 kHz mono PCM16 both ways, 20 ms frames (protocol §3, §4). The microphone delivers 24-bit
// samples in 32-bit slots; we drop the 16 low bits.
#pragma once

#include <Arduino.h>

namespace haro {

// Change here if the wiring changes. The amp shares nothing with the mic.
constexpr int kMicSck = 14;
constexpr int kMicWs = 15;
constexpr int kMicSd = 32;

constexpr int kSpkSck = 26;
constexpr int kSpkWs = 25;
constexpr int kSpkDin = 22;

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
