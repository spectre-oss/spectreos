#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
umask 077
cd "$(dirname "$0")"
w=$(realpath ../../../../../dist/os/spectre-lab/fajita)
[[ $1 =~ ^build\.[a-zA-Z0-9]+$ && $2 =~ ^[0-9a-f]{64}$ ]]
b=$w/uboot61/$1
(cd "$b"; sha256sum --quiet -c SHA256SUMS; echo "$2  boot.img" |sha256sum --quiet -c -)
serial=$(cat "$w/private/serial")
[[ -n "$serial" ]]
verify_phone() {
    local pair reply
    if [[ $(fastboot devices | awk '{print $1}') != "$serial" ]]; then
        echo "Expected exactly the previously verified Fajita in Fastboot." >&2
        return 1
    fi
    for pair in "product: sdm845" "current-slot: b" "unlocked: yes" "slot-successful:b: yes" "slot-unbootable:b: no"; do
        if ! reply=$(timeout 5 fastboot -s "$serial" getvar "${pair%: *}" 2>&1) ||
            ! grep -Fxq "$pair" <<<"$reply"; then
            echo "Fastboot status check failed for ${pair%: *}." >&2
            return 1
        fi
        echo "$pair"
    done
}
verify_phone
verify_phone
ports=()
for p in /sys/bus/usb/devices/*; do
    if [[ -f $p/serial && $(cat "$p/serial") == "$serial" ]]; then ports+=("$p"); fi
done
[[ ${#ports[@]} == 1 && $(cat "${ports[0]}/idProduct") == d00d ]]
d=$(mktemp -d "$w/private/uboot.XXXXXXXX")
echo "$d"
date -u +%FT%TZ > "$d/start"
echo "$2" > "$d/digest"
python3 -B port_watch.py "$(basename "${ports[0]}")" > "$d/host" &
watcher=$!
monitor=
cleanup_watchers() {
    kill "$watcher" 2>/dev/null || true
    if [[ -n $monitor ]]; then kill "$monitor" 2>/dev/null || true; fi
}
trap cleanup_watchers EXIT
python3 -B capture.py "$(basename "${ports[0]}")" "$d" > "$d/events" 2>&1 &
rec=$!
# Read completed files only. A preview failure cannot cancel USB collection.
python3 -B usb_progress.py "$d" "$rec" &
monitor=$!
sleep 1
kill -0 "$rec" "$watcher"
timeout 20 fastboot -s "$serial" boot "$b/boot.img" 2>&1 |tee "$d/boot"
wait "$rec"
grep -E '^[0-9.]+ (absent|[a-f0-9]+:)' "$d/events" || true
verify_phone
date -u +%FT%TZ > "$d/recovery"
python3 -B verify_uboot.py "$d"
