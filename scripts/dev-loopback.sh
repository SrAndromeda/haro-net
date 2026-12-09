#!/usr/bin/env bash
# One-command loopback: a hub on an ephemeral port, a fake device sending a tone, and the audio coming
# straight back. No hardware, no registry (the hub uses a TOML config as a stand-in for 0030).
#
#   scripts/dev-loopback.sh              # 2 s of 440 Hz
#   scripts/dev-loopback.sh --wav a.wav  # test with a real recording
#
# Override with DEVICE_ID / PSK env vars if you want a different identity.
set -euo pipefail

cd "$(dirname "$0")/.."

DEVICE_ID="${DEVICE_ID:-haro-a1b2c3}"
PSK="${PSK:-4242424242424242424242424242424242424242424242424242424242424242}"
PORT="${PORT:-18787}"

config="$(mktemp -t haro-hub)"
trap 'rm -f "$config"; kill "${hub_pid:-}" 2>/dev/null || true' EXIT

cat > "$config" <<EOF
[hub]
id = "hub-dev"
listen = "127.0.0.1:$PORT"
loopback = true

[[devices]]
id = "$DEVICE_ID"
psk = "$PSK"
name = "Dev"
room = "dev"
EOF

cargo build -q -p haro-hub -p haro-fake-device
./target/debug/haro-hub "$config" &
hub_pid=$!
sleep 1

./target/debug/haro-fake-device \
  --url "ws://127.0.0.1:$PORT/device" \
  --device-id "$DEVICE_ID" \
  --psk "$PSK" \
  --seconds 2 \
  --tone 440 \
  "$@"

echo
echo "hub log:"
curl -s "http://127.0.0.1:$PORT/healthz" || true
echo
