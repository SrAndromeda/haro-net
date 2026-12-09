// Device ↔ hub wire format (docs/protocol/device.md §4).
//
// The Rust side lives in crates/haro-proto; this file mirrors it by hand. If the spec changes,
// change both.
#pragma once

#include <stdint.h>
#include <string.h>

namespace haro {

constexpr uint8_t kProtoVersion = 1;
constexpr uint8_t kAudioMagic = 0xA1;
constexpr size_t kHeaderLen = 12;
constexpr uint32_t kSampleRate = 16000;
constexpr size_t kFrameMs = 20;
constexpr size_t kSamplesPerFrame = kSampleRate / 1000 * kFrameMs;  // 320
constexpr size_t kPayloadBytes = kSamplesPerFrame * 2;             // 640
constexpr size_t kFrameBytes = kHeaderLen + kPayloadBytes;         // 652
constexpr size_t kMaxEventBytes = 4096;

// §4 flag bits.
enum FrameFlags : uint8_t {
  kSpeech = 1 << 0,
  kMusic = 1 << 1,
  kFinal = 1 << 2,
  kDiscontinuity = 1 << 3,
};

struct AudioHeader {
  uint8_t flags;
  uint8_t stream_id;
  uint32_t seq;
  uint32_t timestamp;
};

inline void encode_header(const AudioHeader& header, uint8_t* out) {
  out[0] = kAudioMagic;
  out[1] = header.flags;
  out[2] = header.stream_id;
  out[3] = 0;
  out[4] = static_cast<uint8_t>(header.seq);
  out[5] = static_cast<uint8_t>(header.seq >> 8);
  out[6] = static_cast<uint8_t>(header.seq >> 16);
  out[7] = static_cast<uint8_t>(header.seq >> 24);
  out[8] = static_cast<uint8_t>(header.timestamp);
  out[9] = static_cast<uint8_t>(header.timestamp >> 8);
  out[10] = static_cast<uint8_t>(header.timestamp >> 16);
  out[11] = static_cast<uint8_t>(header.timestamp >> 24);
}

// Returns false for anything that is not a well-formed v1 frame.
inline bool decode_header(const uint8_t* in, size_t len, AudioHeader* header) {
  if (len < kHeaderLen || in[0] != kAudioMagic || in[3] != 0) {
    return false;
  }
  header->flags = in[1];
  header->stream_id = in[2];
  header->seq = static_cast<uint32_t>(in[4]) | (static_cast<uint32_t>(in[5]) << 8) |
                (static_cast<uint32_t>(in[6]) << 16) | (static_cast<uint32_t>(in[7]) << 24);
  header->timestamp = static_cast<uint32_t>(in[8]) | (static_cast<uint32_t>(in[9]) << 8) |
                      (static_cast<uint32_t>(in[10]) << 16) | (static_cast<uint32_t>(in[11]) << 24);
  return true;
}

}  // namespace haro
