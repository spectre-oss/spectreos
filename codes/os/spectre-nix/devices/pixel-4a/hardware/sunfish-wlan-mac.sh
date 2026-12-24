#!/bin/sh
# Configure Pixel 4a (sunfish) factory WLAN MAC from CDT NV
# (/proc/device-tree/chosen/cdt/cdb2/wlan_mac1) as documented in
# context/pixel-4a/docs/device-info/wifi.md.
set -eu

IFACE="${1:-wlan0}"
CDT_MAC="/proc/device-tree/chosen/cdt/cdb2/wlan_mac1"

if [ ! -r "$CDT_MAC" ]; then
  echo "sunfish-wlan-mac: $CDT_MAC not present; keeping driver MAC"
  exit 0
fi

HEX="$(od -An -tx1 -N6 "$CDT_MAC" | tr -d ' \n')"
if [ "${#HEX}" -ne 12 ]; then
  echo "sunfish-wlan-mac: invalid length in $CDT_MAC; keeping driver MAC"
  exit 0
fi

# Reject all-zero, broadcast, multicast (bit 0), or locally administered (bit 1)
# addresses (matching stock google_wlan_mac.c).
if [ "$HEX" = "000000000000" ] || [ "$HEX" = "ffffffffffff" ]; then
  echo "sunfish-wlan-mac: invalid factory MAC; keeping driver MAC"
  exit 0
fi

FIRST_BYTE="$(printf '%d' "0x${HEX%??????????}")"
if [ $((FIRST_BYTE & 3)) -ne 0 ]; then
  echo "sunfish-wlan-mac: non-factory/multicast MAC; keeping driver MAC"
  exit 0
fi

MAC="$(printf '%s' "$HEX" | sed 's/\(..\)/\1:/g; s/:$//')"

if ! ip link show dev "$IFACE" >/dev/null 2>&1 && ip link show dev wld0 >/dev/null 2>&1; then
  IFACE="wld0"
fi

WAS_UP=0
if ip link show dev "$IFACE" 2>/dev/null | grep -q '<[^>]*UP[^>]*>'; then
  WAS_UP=1
fi

TRIES=0
while [ "$TRIES" -lt 5 ]; do
  if ip link set dev "$IFACE" down && ip link set dev "$IFACE" address "$MAC"; then
    echo "sunfish-wlan-mac: configured $IFACE factory address"
    if [ "$WAS_UP" -eq 1 ]; then
      ip link set dev "$IFACE" up || true
    fi
    exit 0
  fi
  TRIES=$((TRIES + 1))
  sleep 1
done

echo "sunfish-wlan-mac: failed to set $IFACE address after retries" >&2
exit 1
