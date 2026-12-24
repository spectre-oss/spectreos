#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# One RAM-only Sunfish U-Boot USB enumeration diagnostic. No flash commands.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
image="$repo_root/dist/os/build/pixel-4a/diagnostics/uboot-usb-enum-707258c7/boot.img"
gate="$repo_root/codes/os/spectre-nix/scripts/check-pixel4a-recovery.py"
expected=707258c702bf23a2ec77cc0b12030fc279e7ac89f5f7422b52ced5cc8c757b51

for tool in adb fastboot timeout python3 sha256sum awk; do
    command -v "$tool" >/dev/null || { echo "Missing $tool. No phone action taken." >&2; exit 2; }
done
timeout 5s fastboot --version >/dev/null

if [[ ! -f "$image" ]] || [[ "$(sha256sum "$image" | cut -d' ' -f1)" != "$expected" ]]; then
    echo "Diagnostic image is missing or has changed; no phone action taken." >&2
    exit 2
fi
serial="$(timeout 10s adb -d get-serialno)"
if [[ ! "$serial" =~ ^[A-Za-z0-9._:-]+$ ]] || [[ "$serial" == unknown ]]; then
    echo "ADB serial could not be verified; no phone action taken." >&2
    exit 2
fi
python3 "$gate" --expected-serial "$serial" --before-boot
android_property() {
    timeout 10s adb -s "$serial" shell getprop "$1"
}
build="$(android_property ro.build.id)"
if [[ "$build" != TQ3A.230805.001.S2 ||
      "$(android_property ro.boot.flash.locked)" != 0 ||
      "$(android_property ro.boot.vbmeta.device_state)" != unlocked ]]; then
    echo "Unexpected Android build or bootloader state. No reboot requested." >&2
    exit 2
fi
if [[ "${1:-}" == --preflight-only ]]; then
    echo "RAM control preflight passed. Android remains running."
    exit 0
fi
if [[ "$#" != 1 || "$1" != --supervised ]]; then
    echo "Use --preflight-only or --supervised with an observer present." >&2
    exit 2
fi
echo "Android baseline confirmed. Starting one RAM-only U-Boot diagnostic."
timeout 10s adb -s "$serial" reboot bootloader

found=0
for _ in {1..30}; do
    if timeout 3s fastboot devices 2>/dev/null |
        awk -v expected="$serial" 'NF { n++ } $1 == expected && $2 == "fastboot" { ok++ } END { exit !(n == 1 && ok == 1) }'; then
        found=1
        break
    fi
    sleep 1
done
if [[ "$found" != 1 ]]; then
    echo "Fastboot device not confirmed. No image was sent; inspect phone screen." >&2
    exit 2
fi

check_fastboot_var() {
    timeout 5s fastboot -s "$serial" getvar "$1" 2>&1 |
        awk -v key="$1:" -v value="$2" '$1 == key { count++; actual=$2 } END { exit !(count == 1 && actual == value) }'
}
if ! check_fastboot_var product sunfish || ! check_fastboot_var current-slot b ||
   ! check_fastboot_var unlocked yes; then
    echo "Fastboot identity, slot or unlock check failed. No image sent. Inspect the phone." >&2
    exit 2
fi

echo "Sending verified diagnostic with fastboot boot (RAM only)."
if ! timeout 60s fastboot -s "$serial" boot "$image"; then
    echo "RAM boot command failed; inspect the phone before any further test." >&2
    exit 2
fi

acm_seen=0
probe_acm_seen=0
heartbeat_seen=0
is_heartbeat() {
    local path=$1
    [[ -r "$path/idVendor" && -r "$path/idProduct" &&
       "$(<"$path/idVendor")" == 18d1 && "$(<"$path/idProduct")" == 4ee7 &&
       -r "$path/product" && "$(<"$path/product")" == "Sunfish USB heartbeat" &&
       -r "$path/serial" && "$(<"$path/serial")" == sunfish-lab ]]
}
usb_ids_for_tty() {
    local path
    path="$(readlink -f "/sys/class/tty/${1##*/}/device" 2>/dev/null)" || return 1
    while [[ "$path" != / ]]; do
        if [[ -r "$path/idVendor" && -r "$path/idProduct" ]]; then
            printf '%s:%s\n' "$(<"$path/idVendor")" "$(<"$path/idProduct")"
            return 0
        fi
        path="${path%/*}"
        [[ -n "$path" ]] || path=/
    done
    return 1
}
for _ in {1..40}; do
    # USB enumeration can succeed even on hosts without cdc_acm.
    for path in /sys/bus/usb/devices/*; do
        if is_heartbeat "$path" 2>/dev/null; then
            heartbeat_seen=1
        fi
    done
    for node in /dev/ttyACM*; do
        if [[ -c "$node" ]]; then
            acm_seen=1
            if [[ "$(usb_ids_for_tty "$node" || true)" == 18d1:4ee7 ]]; then
                probe_acm_seen=1
            fi
        fi
    done
    sleep 1
done
echo "ttyACM device observed during 40-second window: $acm_seen"
echo "Expected diagnostic USB ID 18d1:4ee7 observed on ttyACM: $probe_acm_seen"
echo "U-Boot heartbeat product and lab serial observed over USB: $heartbeat_seen"

for _ in {1..45}; do
    if recovery="$(python3 "$gate" --expected-serial "$serial" 2>&1)" &&
       [[ "$(android_property ro.build.id)" == "$build" ]]; then
        printf '%s\n' "$recovery"
        echo "Android recovery confirmed after RAM diagnostic."
        exit 0
    fi
    sleep 2
done
echo "Android recovery is unproven. Inspect the phone; hold Power to restart if needed." >&2
exit 2
