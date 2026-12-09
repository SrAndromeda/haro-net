// Copy to include/secrets.h (gitignored) and fill in.
//
// The PSK is issued by the registry at enrollment (POST /api/v1/enroll);
// see docs/decisions/0030 and 0031. 64 hex chars.
#pragma once

#define HARO_WIFI_SSID "my-wifi"
#define HARO_WIFI_PASS "my-password"

// Registry, used only when the cached hub URL fails (protocol §2).
#define HARO_REGISTRY_URL "http://192.168.1.10:8790"

// Hub to dial on first boot. After a session the device keeps using it.
#define HARO_HUB_URL "ws://192.168.1.10:8787/device"

// Per-device pre-shared key, 64 hex chars.
#define HARO_PSK_HEX "0000000000000000000000000000000000000000000000000000000000000000"
