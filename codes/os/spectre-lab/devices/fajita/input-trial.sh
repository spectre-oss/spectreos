#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
umask 077
cd "$(dirname "$0")"
w=$(realpath ../../../../../dist/os/spectre-lab/fajita)
case ${1:-} in
    --screen-contacts) b=$w/screen-contacts; digest=0f6a356574a8e93ec257f126828613b08d5e2cf167760e4412c38677ae21ff74 ;;
    --screen) b=$w/screen; digest=c584f241fa0981e2f9d34bee63c075e4be5d73c5eab401a2a8faed51f60f174d ;;
    --wake) b=$w/wake; digest=a5b13dc9caf2ffe2fa770928de38a058e3d910fef3f1ccfe294ef8ea7418d8b3 ;;
    --contacts) b=$w/contacts; digest=14f658c4862b0b07ddf0bc8b5a5642c08cfc36ed2d4f43bd85a7ec5668c5373a ;;
    --slider) b=$w/slider; digest=59f282cdd6ab6de8acdbaf36b1c108fe6d7ae6315c42187a00858d3edb06b9d2 ;;
    "")
        digest=3528f8743f91caac196d217c02d009eef2aaaa20b417760ff941b039c4cef68e
        b=$w/input-fs ;;
    *) exit 2 ;;
esac
(cd "$b"; sha256sum --quiet -c SHA256SUMS; echo "$digest  boot.img" |sha256sum --quiet -c -)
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
if [[ ${1:-} == --screen* ]]; then
    basename "${ports[0]}" >"$w/private/screen-port"
    timeout 20 fastboot -s "$serial" boot "$b/boot.img"
    python3 -B screen-control.py OFF --wait 32
    if [[ $1 == --screen-contacts ]]; then python3 -B screen-control.py SWITCH; fi
    exit 0
fi
d=$(mktemp -d "$w/private/input.XXXXXXXX")
echo "$d"
date -u +%FT%TZ > "$d/start"
echo "$digest" > "$d/digest"
python3 -B port_watch.py "$(basename "${ports[0]}")" > "$d/host" &
watcher=$!
cleanup_watchers() {
    kill "$watcher" 2>/dev/null || true
}
trap cleanup_watchers EXIT
python3 -B capture.py "$(basename "${ports[0]}")" "$d" > "$d/events" 2>&1 &
rec=$!
sleep 1
kill -0 "$rec" "$watcher"
timeout 20 fastboot -s "$serial" boot "$b/boot.img" 2>&1 |tee "$d/boot"
wait "$rec"
grep -E '^[0-9.]+ (absent|[a-f0-9]+:)' "$d/events" || true
verify_phone
date -u +%FT%TZ > "$d/recovery"
if [[ ${1:-} == --contacts ]]; then
    python3 -B verify_contacts.py "$d"
else
    python3 -B verify_input_fs.py "$d"
fi
if [[ ${1:-} == --wake ]]; then
    python3 -B verify_wake.py "$d"
fi
