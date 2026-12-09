#include "audio.h"

#include <driver/i2s.h>

#include "proto.h"

namespace haro {
namespace {

constexpr i2s_port_t kMicPort = I2S_NUM_0;
constexpr i2s_port_t kSpkPort = I2S_NUM_1;

// The INMP441 puts its 24 bits in the high half of a 32-bit slot: shift down and saturate.
inline int16_t to_pcm16(int32_t raw) {
  int32_t value = raw >> 16;
  if (value > INT16_MAX) value = INT16_MAX;
  if (value < INT16_MIN) value = INT16_MIN;
  return static_cast<int16_t>(value);
}

bool init_mic() {
  i2s_config_t config = {};
  config.mode = static_cast<i2s_mode_t>(I2S_MODE_MASTER | I2S_MODE_RX);
  config.sample_rate = kSampleRate;
  config.bits_per_sample = I2S_BITS_PER_SAMPLE_32BIT;
  config.channel_format = I2S_CHANNEL_FMT_ONLY_LEFT;  // L/R tied low
  config.communication_format = I2S_COMM_FORMAT_STAND_I2S;
  config.intr_alloc_flags = ESP_INTR_FLAG_LEVEL1;
  config.dma_buf_count = 4;
  config.dma_buf_len = kSamplesPerFrame;
  config.use_apll = false;
  config.tx_desc_auto_clear = false;
  config.fixed_mclk = 0;

  if (i2s_driver_install(kMicPort, &config, 0, nullptr) != ESP_OK) {
    Serial.println("[audio] mic driver install failed");
    return false;
  }
  i2s_pin_config_t pins = {};
  pins.bck_io_num = kMicSck;
  pins.ws_io_num = kMicWs;
  pins.data_out_num = I2S_PIN_NO_CHANGE;
  pins.data_in_num = kMicSd;
  if (i2s_set_pin(kMicPort, &pins) != ESP_OK) {
    Serial.println("[audio] mic pin config failed");
    return false;
  }
  i2s_zero_dma_buffer(kMicPort);
  return true;
}

bool init_speaker() {
  i2s_config_t config = {};
  config.mode = static_cast<i2s_mode_t>(I2S_MODE_MASTER | I2S_MODE_TX);
  config.sample_rate = kSampleRate;
  config.bits_per_sample = I2S_BITS_PER_SAMPLE_16BIT;
  config.channel_format = I2S_CHANNEL_FMT_ONLY_LEFT;
  config.communication_format = I2S_COMM_FORMAT_STAND_I2S;
  config.intr_alloc_flags = ESP_INTR_FLAG_LEVEL1;
  config.dma_buf_count = 4;
  config.dma_buf_len = kSamplesPerFrame;
  config.use_apll = false;
  config.tx_desc_auto_clear = true;  // play silence on underrun instead of repeating old data
  config.fixed_mclk = 0;

  if (i2s_driver_install(kSpkPort, &config, 0, nullptr) != ESP_OK) {
    Serial.println("[audio] speaker driver install failed");
    return false;
  }
  i2s_pin_config_t pins = {};
  pins.bck_io_num = kSpkSck;
  pins.ws_io_num = kSpkWs;
  pins.data_out_num = kSpkDin;
  pins.data_in_num = I2S_PIN_NO_CHANGE;
  if (i2s_set_pin(kSpkPort, &pins) != ESP_OK) {
    Serial.println("[audio] speaker pin config failed");
    return false;
  }
  i2s_zero_dma_buffer(kSpkPort);
  return true;
}

// Single-producer (WebSocket callback) / single-consumer (audio task) ring buffer.
int16_t g_ring[kPlaybackSamples];
size_t g_head = 0;  // next write
size_t g_tail = 0;  // next read
portMUX_TYPE g_ring_mux = portMUX_INITIALIZER_UNLOCKED;

int16_t g_silence[kSamplesPerFrame] = {0};

}  // namespace

bool audio_begin() {
  pinMode(kLedPin, OUTPUT);
  digitalWrite(kLedPin, LOW);
  pinMode(kButtonPin, INPUT_PULLUP);
  return init_mic() && init_speaker();
}

bool mic_read(int16_t* out, size_t samples) {
  static int32_t raw[kSamplesPerFrame];
  if (samples > kSamplesPerFrame) {
    samples = kSamplesPerFrame;
  }
  size_t want = samples * sizeof(int32_t);
  size_t got = 0;
  esp_err_t err = i2s_read(kMicPort, raw, want, &got, portMAX_DELAY);
  if (err != ESP_OK || got < want) {
    return false;
  }
  for (size_t i = 0; i < samples; ++i) {
    out[i] = to_pcm16(raw[i]);
  }
  return true;
}

void playback_clear() {
  portENTER_CRITICAL(&g_ring_mux);
  g_head = g_tail = 0;
  portEXIT_CRITICAL(&g_ring_mux);
}

void playback_push(const int16_t* samples, size_t count) {
  portENTER_CRITICAL(&g_ring_mux);
  for (size_t i = 0; i < count; ++i) {
    size_t next = (g_head + 1) % kPlaybackSamples;
    if (next == g_tail) {
      break;  // full: drop the newest, latency wins over completeness (§4)
    }
    g_ring[g_head] = samples[i];
    g_head = next;
  }
  portEXIT_CRITICAL(&g_ring_mux);
}

size_t playback_available() {
  portENTER_CRITICAL(&g_ring_mux);
  size_t used = (g_head + kPlaybackSamples - g_tail) % kPlaybackSamples;
  portEXIT_CRITICAL(&g_ring_mux);
  return used;
}

void playback_write(size_t samples) {
  static int16_t chunk[kSamplesPerFrame];
  if (samples > kSamplesPerFrame) {
    samples = kSamplesPerFrame;
  }
  size_t copied = 0;
  portENTER_CRITICAL(&g_ring_mux);
  while (copied < samples && g_tail != g_head) {
    chunk[copied++] = g_ring[g_tail];
    g_tail = (g_tail + 1) % kPlaybackSamples;
  }
  portEXIT_CRITICAL(&g_ring_mux);

  size_t sent = 0;
  if (copied > 0) {
    size_t bytes = 0;
    i2s_write(kSpkPort, chunk, copied * sizeof(int16_t), &bytes, portMAX_DELAY);
    sent = bytes / sizeof(int16_t);
  }
  if (sent < samples) {
    size_t missing = samples - sent;
    size_t bytes = 0;
    i2s_write(kSpkPort, g_silence, missing * sizeof(int16_t), &bytes, portMAX_DELAY);
  }
}

}  // namespace haro
