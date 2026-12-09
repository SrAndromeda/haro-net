# 0031: Device ↔ hub authentication: per-device PSK now, pinned TLS later

- **Status:** Accepted
- **Date:** 2026-12-09
- **Amends:** 0028 (`ws://` on the LAN)

## Context
0028 chose plain `ws://` on the LAN and deferred `wss://`. 0030 introduces a per-device PSK for
enrollment. The question is whether the device should instead hold a key pair (ECDSA/Ed25519) and
authenticate with signatures or mutual TLS.

What the WROOM-32D actually costs:

| Piece | Cost on ESP32 | Note |
|---|---|---|
| ECDSA P-256 sign / verify | ~ms | ECC accelerator, driven by mbedTLS |
| Ed25519 | ~ms | only with mbedTLS 3.x (ESP-IDF 5.x) |
| AES / SHA-256 / TRNG | hardware | negligible |
| Key pair in NVS | ~100 B | trivial |
| **TLS 1.2 handshake (mbedTLS)** | **~30–45 KB heap transient**, ~150 KB flash | the real cost |
| Client certificate (mTLS) | +1–2 KB flash per cert, and a clock | no RTC battery: SNTP before date validation, or pin the cert |

Free heap on a WROOM-32D with Wi-Fi up is ~250–300 KB; audio buffers at 16 kHz mono PCM16 take
32–64 KB. TLS fits, but it is the largest single RAM consumer in the firmware, for a LAN that WPA2/WPA3
already encrypts on the air.

## Decision
1. **v1: PSK + HMAC-SHA256 challenge-response** over `ws://`, one 32-byte secret per device, issued
   at enrollment (0030). The hub sends a random nonce; the device answers
   `HMAC-SHA256(psk, nonce || device_id)`. Protects against impersonating a device to the hub.
   No confidentiality layer of our own: on-air secrecy comes from WPA2/WPA3.
2. **v2: `wss://` with the hub's certificate pinned in the firmware** (fingerprint, not a CA chain,
   not date validation), so the device can detect a fake hub. The PSK handshake stays as the
   authentication of the device.
3. **Key pairs / mTLS: not now.** Documented as the upgrade path if devices ever leave the home LAN
   or need per-device revocation without a shared secret (the registry already holds the mapping, so
   it can hold public keys instead of PSKs).

## Why not a key pair from day one
- A signature alone gives authentication, not confidentiality — the confidentiality argument only
  arrives with TLS, which is where the RAM cost is.
- It adds a pairing flow (public key registration) on top of a PSK flow the registry needs anyway.
- The threat model is "another device on my own LAN", not "hostile network".

## Why not mTLS now
No RTC means certificate dates are unusable without SNTP first; client certs add flash and a
per-device provisioning step. Pinned server cert (v2) gets most of the benefit for a fraction of the
cost.

## Consequences
- The PSK is the only device secret: 32 bytes in NVS, issued by the registry, rotated by deleting the
  device in the panel and re-enrolling.
- Compromise of one device leaks only that device's PSK; the hub can revoke a single device.
- Anyone who can sniff the LAN and replay... nothing: the nonce is fresh per connection. Anyone who
  can read the PSK (flash dump) can impersonate that device — physical access, out of scope.
- Moving to v2 is a firmware change plus a hub listener on `wss://`; the handshake and the event
  protocol do not change.
