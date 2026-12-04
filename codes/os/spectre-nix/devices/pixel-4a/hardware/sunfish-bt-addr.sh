#!/bin/sh
# Configure Pixel 4a (sunfish) WCN3990 Bluetooth public address.
# WCN3990 boots unconfigured (missing public-address) until assigned via btmgmt.
# Prefers factory CDT NV (/proc/device-tree/chosen/cdt/cdb2/bt_addr) when
# present, falling back to a stable locally-administered address from machine-id.
set -eu

for _ in $(seq 1 30); do
  [ -d /sys/class/bluetooth/hci0 ] && break
  sleep 0.5
done
[ -d /sys/class/bluetooth/hci0 ] || exit 0

config=$(btmgmt --index 0 config)
case "$config" in
  *"missing options:"*"public-address"*)
    address=""
    cdt_bt="/proc/device-tree/chosen/cdt/cdb2/bt_addr"
    if [ -r "$cdt_bt" ]; then
      hex=$(od -An -tx1 -N6 "$cdt_bt" | tr -d ' \n')
      if [ "${#hex}" -eq 12 ] && [ "$hex" != "000000000000" ] && [ "$hex" != "ffffffffffff" ]; then
        address=$(printf '%s' "$hex" | sed 's/\(..\)/\1:/g; s/:$//')
      fi
    fi
    if [ -z "$address" ]; then
      digest=$(sha256sum /etc/machine-id)
      suffix=$(printf '%s\n' "$digest" | cut -c1-10 | sed 's/../:&/g')
      address="02$suffix"
    fi
    btmgmt --index 0 public-addr "$address"
    ;;
esac
