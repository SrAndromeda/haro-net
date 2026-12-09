// haro-net device firmware (0012, 0017, 0028, 0031).
//
// Boot (protocol §2): Wi-Fi → hub WebSocket → challenge/auth/ready → stream mic, play audio.
// Transport: one WebSocket, binary audio frames, JSON events (0028).
// Identity: `haro-` + last 3 MAC bytes; auth: HMAC-SHA256 with the per-device PSK (0031).

#include <Arduino.h>
#include <ArduinoJson.h>
#include <HTTPClient.h>
#include <WebSocketsClient.h>
#include <WiFi.h>
#include <mbedtls/md.h>

#include "audio.h"
#include "proto.h"
#include "secrets.h"

using namespace haro;

namespace {

constexpr uint32_t kStateEveryMs = 10000;
constexpr uint32_t kPingEveryMs = 10000;

WebSocketsClient g_ws;

char g_device_id[16] = "haro-000000";
char g_hub_url[96];
uint8_t g_psk[32];
char g_nonce[40];

volatile bool g_ready = false;
volatile bool g_mic_on = true;
volatile bool g_refused = false;
volatile uint8_t g_led_pattern = 1;  // 0 off, 1 idle, 2 listening, 3 thinking, 4 speaking, 5 error

uint32_t g_seq = 0;
uint32_t g_timestamp = 0;
uint32_t g_next_frame_ms = 0;
uint32_t g_next_state_ms = 0;
uint32_t g_next_blink_ms = 0;
uint32_t g_next_ping_ms = 0;
bool g_led_state = false;

void hex_to_bytes(const char* hex, uint8_t* out, size_t bytes) {
  for (size_t i = 0; i < bytes; ++i) {
    char pair[3] = {hex[i * 2], hex[i * 2 + 1], 0};
    out[i] = static_cast<uint8_t>(strtoul(pair, nullptr, 16));
  }
}

void bytes_to_hex(const uint8_t* in, size_t bytes, char* out) {
  static const char* digits = "0123456789abcdef";
  for (size_t i = 0; i < bytes; ++i) {
    out[i * 2] = digits[in[i] >> 4];
    out[i * 2 + 1] = digits[in[i] & 0x0F];
  }
  out[bytes * 2] = 0;
}

void hmac_hex(const char* nonce, char* out) {
  uint8_t digest[32];
  mbedtls_md_context_t ctx;
  mbedtls_md_init(&ctx);
  const mbedtls_md_info_t* info = mbedtls_md_info_from_type(MBEDTLS_MD_SHA256);
  mbedtls_md_setup(&ctx, info, 1);
  mbedtls_md_hmac_starts(&ctx, g_psk, sizeof(g_psk));
  mbedtls_md_hmac_update(&ctx, reinterpret_cast<const uint8_t*>(nonce), strlen(nonce));
  mbedtls_md_hmac_update(&ctx, reinterpret_cast<const uint8_t*>(g_device_id), strlen(g_device_id));
  mbedtls_md_hmac_finish(&ctx, digest);
  mbedtls_md_free(&ctx);
  bytes_to_hex(digest, sizeof(digest), out);
}

void send_json(JsonDocument& doc) {
  String out;
  serializeJson(doc, out);
  g_ws.sendTXT(out);
}

// §3 step 2.
void send_auth(const char* nonce) {
  char mac[65];
  hmac_hex(nonce, mac);

  JsonDocument doc;
  doc["type"] = "auth";
  doc["proto"] = kProtoVersion;
  doc["device_id"] = g_device_id;
  doc["fw"] = HARO_FW_VERSION;
  doc["nonce"] = nonce;
  doc["mac"] = mac;
  JsonArray caps = doc["caps"].to<JsonArray>();
  caps.add("mic");
  caps.add("spk");
  caps.add("btn");
  caps.add("led");
  JsonObject audio = doc["audio"].to<JsonObject>();
  audio["sample_rate"] = kSampleRate;
  audio["channels"] = 1;
  audio["format"] = "pcm_s16le";
  audio["frame_ms"] = kFrameMs;
  send_json(doc);
  Serial.println("[ws] auth sent");
}

void send_state() {
  JsonDocument doc;
  doc["type"] = "state";
  doc["mic"] = g_mic_on ? "on" : "off";
  doc["playing"] = playback_available() > 0;
  doc["underruns"] = 0;
  doc["mic_drop"] = 0;
  doc["rssi"] = WiFi.RSSI();
  doc["heap"] = ESP.getFreeHeap();
  send_json(doc);
}

void send_button(const char* action) {
  JsonDocument doc;
  doc["type"] = "button";
  doc["id"] = "main";
  doc["action"] = action;
  send_json(doc);
}

// §4: one 20 ms frame per message, header + PCM16 payload.
void send_audio_frame(const int16_t* samples, size_t count, uint8_t flags) {
  static uint8_t frame[kFrameBytes];
  AudioHeader header{};
  header.flags = flags;
  header.stream_id = 1;
  header.seq = g_seq++;
  header.timestamp = g_timestamp;
  encode_header(header, frame);
  memcpy(frame + kHeaderLen, samples, count * sizeof(int16_t));
  g_ws.sendBIN(frame, kHeaderLen + count * sizeof(int16_t));
}

// §5 hub → device.
void handle_event(const uint8_t* payload, size_t length) {
  JsonDocument doc;
  if (deserializeJson(doc, payload, length) != DeserializationError::Ok) {
    Serial.println("[ws] unparsable event");
    return;
  }
  const char* type = doc["type"] | "";

  if (strcmp(type, "challenge") == 0) {
    const char* nonce = doc["nonce"] | "";
    strncpy(g_nonce, nonce, sizeof(g_nonce) - 1);
    g_nonce[sizeof(g_nonce) - 1] = 0;
    if (strlen(g_nonce) != 32) {
      Serial.println("[ws] bad nonce");
      return;
    }
    send_auth(g_nonce);
  } else if (strcmp(type, "ready") == 0) {
    g_ready = true;
    g_refused = false;
    g_mic_on = true;
    g_next_frame_ms = millis();
    g_next_state_ms = millis() + kStateEveryMs;
    g_next_ping_ms = millis() + kPingEveryMs;
    Serial.printf("[ws] ready: %s (%s), session %s\n", (const char*)(doc["name"] | ""),
                  (const char*)(doc["room"] | ""), (const char*)(doc["session"] | ""));
  } else if (strcmp(type, "error") == 0) {
    g_ready = false;
    g_refused = true;
    Serial.printf("[ws] hub error: %s\n", (const char*)(doc["code"] | "?"));
  } else if (strcmp(type, "mic") == 0) {
    g_mic_on = strcmp(doc["state"] | "on", "on") == 0;
  } else if (strcmp(type, "flush") == 0) {
    playback_clear();
  } else if (strcmp(type, "led") == 0) {
    const char* pattern = doc["pattern"] | "idle";
    if (strcmp(pattern, "off") == 0) g_led_pattern = 0;
    else if (strcmp(pattern, "idle") == 0) g_led_pattern = 1;
    else if (strcmp(pattern, "listening") == 0) g_led_pattern = 2;
    else if (strcmp(pattern, "thinking") == 0) g_led_pattern = 3;
    else if (strcmp(pattern, "speaking") == 0) g_led_pattern = 4;
    else g_led_pattern = 5;
  } else if (strcmp(type, "volume") == 0) {
    // No mixer yet: the MAX98357A gain is wired, not controlled (0017). Log and ignore.
    Serial.printf("[ws] volume %d\n", (int)(doc["level"] | 0));
  }
}

void on_ws_event(WStype_t type, uint8_t* payload, size_t length) {
  switch (type) {
    case WStype_CONNECTED:
      g_ready = false;
      Serial.println("[ws] connected, waiting for challenge");
      break;
    case WStype_DISCONNECTED:
      g_ready = false;
      playback_clear();
      Serial.println("[ws] disconnected");
      break;
    case WStype_TEXT:
      handle_event(payload, length);
      break;
    case WStype_BIN: {
      if (!g_ready) break;
      AudioHeader header{};
      if (!decode_header(payload, length, &header)) break;
      size_t samples = (length - kHeaderLen) / sizeof(int16_t);
      if (header.flags & kDiscontinuity) {
        playback_clear();
      }
      playback_push(reinterpret_cast<const int16_t*>(payload + kHeaderLen), samples);
      break;
    }
    default:
      break;
  }
}

void connect_hub() {
  // ws://host:port/path
  const char* rest = g_hub_url;
  if (strncmp(rest, "ws://", 5) != 0) {
    Serial.println("[ws] only ws:// URLs are supported in v1 (0031)");
    return;
  }
  rest += 5;
  const char* slash = strchr(rest, '/');
  if (!slash) return;
  String authority(rest, slash - rest);
  String path(slash);
  int colon = authority.indexOf(':');
  String host = colon < 0 ? authority : authority.substring(0, colon);
  uint16_t port = colon < 0 ? 80 : static_cast<uint16_t>(authority.substring(colon + 1).toInt());

  g_ws.begin(host.c_str(), port, path.c_str());
  g_ws.onEvent(on_ws_event);
  g_ws.setReconnectInterval(2000);
  g_ws.enableHeartbeat(15000, 3000, 2);
  Serial.printf("[ws] connecting to %s:%u%s\n", host.c_str(), port, path.c_str());
}

// §2 step 3: ask the registry for the hub URL when the cached one fails.
String registry_lookup() {
  HTTPClient http;
  String url = String(HARO_REGISTRY_URL) + "/api/v1/devices/" + g_device_id + "/hub";
  http.begin(url);
  http.setTimeout(4000);
  int status = http.GET();
  String hub;
  if (status == 200) {
    JsonDocument doc;
    if (deserializeJson(doc, http.getString()) == DeserializationError::Ok) {
      hub = String((const char*)(doc["url"] | ""));
    }
  }
  http.end();
  return hub;
}

void update_led() {
  uint32_t now = millis();
  if (g_ready) {
    digitalWrite(kLedPin, HIGH);
    return;
  }
  if (now >= g_next_blink_ms) {
    g_next_blink_ms = now + (g_refused ? 100 : 500);
    g_led_state = !g_led_state;
    digitalWrite(kLedPin, g_led_state ? HIGH : LOW);
  }
}

void wifi_begin() {
  WiFi.mode(WIFI_STA);
  WiFi.setSleep(false);  // mic latency over power
  WiFi.begin(HARO_WIFI_SSID, HARO_WIFI_PASS);
  Serial.print("[wifi] connecting");
  uint32_t deadline = millis() + 20000;
  while (WiFi.status() != WL_CONNECTED && millis() < deadline) {
    delay(250);
    Serial.print('.');
  }
  Serial.println();
  if (WiFi.status() == WL_CONNECTED) {
    Serial.printf("[wifi] %s\n", WiFi.localIP().toString().c_str());
  } else {
    Serial.println("[wifi] failed, will keep retrying in loop()");
  }
}

}  // namespace

void setup() {
  Serial.begin(115200);
  delay(200);
  Serial.printf("\nharo-net device %s, protocol v%u\n", HARO_FW_VERSION, kProtoVersion);

  uint8_t mac[6];
  WiFi.macAddress(mac);
  snprintf(g_device_id, sizeof(g_device_id), "haro-%02x%02x%02x", mac[3], mac[4], mac[5]);
  Serial.printf("[id] %s\n", g_device_id);

  strncpy(g_hub_url, HARO_HUB_URL, sizeof(g_hub_url) - 1);
  hex_to_bytes(HARO_PSK_HEX, g_psk, sizeof(g_psk));

  audio_begin();
  wifi_begin();
  connect_hub();
}

void loop() {
  g_ws.loop();
  update_led();

  if (WiFi.status() != WL_CONNECTED) {
    delay(50);
    return;
  }

  // One tick per 20 ms frame: drain the mic (which paces us) and feed the amplifier.
  uint32_t now = millis();
  if (!g_ready) {
    if (g_refused) {
      // 4401/4404: the cached PSK or mapping is wrong. Try the registry once (§2).
      String hub = registry_lookup();
      if (hub.length() > 0 && hub != g_hub_url) {
        hub.toCharArray(g_hub_url, sizeof(g_hub_url));
        g_refused = false;
        connect_hub();
      } else {
        delay(3000);
      }
    }
    delay(10);
    return;
  }

  static int16_t mic[kSamplesPerFrame];
  if (now >= g_next_frame_ms) {
    g_next_frame_ms += kFrameMs;
    if (g_next_frame_ms < now) {
      g_next_frame_ms = now + kFrameMs;  // we fell behind; resync
    }

    if (mic_read(mic, kSamplesPerFrame)) {
      if (g_mic_on) {
        send_audio_frame(mic, kSamplesPerFrame, kSpeech);
      }
      g_timestamp += kFrameMs;
    }

    // The hub paces playback; we drain one frame per tick (silence on underrun, §4).
    playback_write(kSamplesPerFrame);
  }

  if (now >= g_next_state_ms) {
    g_next_state_ms = now + kStateEveryMs;
    send_state();
  }

  if (now >= g_next_ping_ms) {
    g_next_ping_ms = now + kPingEveryMs;
    // The WebSocket library's heartbeat covers liveness; a state event every 10 s is the
    // application-level signal (§6). Nothing else to do here.
  }

  // Button: short press = press/release edges; long handled by the hub's agent loop later.
  static bool last_pressed = false;
  static uint32_t pressed_at = 0;
  bool pressed = digitalRead(kButtonPin) == LOW;
  if (pressed != last_pressed) {
    last_pressed = pressed;
    if (pressed) {
      pressed_at = millis();
      send_button("press");
    } else {
      send_button("release");
    }
  } else if (pressed && millis() - pressed_at > 600 && millis() - pressed_at < 700) {
    send_button("long");
  }
}
