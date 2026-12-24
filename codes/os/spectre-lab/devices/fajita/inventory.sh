#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# PID 1 requests the bootloader when this exits or after 35 seconds.
set -eu
export PATH=/bin
sys=/sys
dt=$sys/firmware/devicetree/base
model=$(tr -d '\000' < "$dt/model")
[ "$model" = "OnePlus 6T" ] || exit 1
[ "$(tr '\000' '\n' < "$dt/compatible")" = "oneplus,fajita
qcom,sdm845" ] || exit 1
for node in ufshc@1d84000 phy@1d87000 mmc@8804000; do
    [ "$(tr -d '\000' < "$dt/soc@0/$node/status")" = disabled ] || exit 1
done
for block in "$sys"/block/*; do
    [ -e "$block" ] || continue
    case "${block##*/}" in ram*|loop*|zram*) ;; *) exit 1 ;; esac
done
mount -t configfs configfs /sys/kernel/config
g=/sys/kernel/config/usb_gadget/lab
mkdir -p "$g"
echo 0x1d6b > "$g/idVendor"
echo 0x0104 > "$g/idProduct"
mkdir -p "$g/strings/0x409" "$g/configs/c.1/strings/0x409" "$g/functions/acm.usb0"
echo SpectreOS > "$g/strings/0x409/manufacturer"
echo Fajita-Lab > "$g/strings/0x409/product"
echo FAJITA-LAB-01 > "$g/strings/0x409/serialnumber"
echo inventory > "$g/configs/c.1/strings/0x409/configuration"
ln -s "$g/functions/acm.usb0" "$g/configs/c.1/acm.usb0"
while :; do
    set -- /sys/class/udc/*
    if [ "$#" = 1 ] && [ -e "$1" ] && echo "${1##*/}" > "$g/UDC"; then break; fi
    sleep 1
done
# Keep observing even when a write to ttyGS0 blocks on the host.
udc=$1
# One-shot test fixture. The default image never requests a disconnect.
fixture=no
case " $(cat /proc/cmdline) " in
    *" lab_reconnect=1 "*) fixture=yes ;;
esac
(
    stable=
    misses=
    retries=
    while :; do
        state=$(cat "$udc/state") || exit 1
        power=$(cat "$udc/device/power/runtime_status" 2>/dev/null || echo unknown)
        echo "fajita-lab USB state=$state runtime=$power retry=${#retries}" > /dev/kmsg
        if [ "$fixture" = yes ] && [ "$state" = configured ]; then
            stable=${stable}x
            if [ "${#stable}" -ge 5 ] && [ "$(cat "$udc/state")" = configured ]; then
                fixture=no
                echo "fajita-lab test disconnect" > /dev/kmsg
                echo disconnect > "$udc/soft_connect"
                sleep 2
                echo connect > "$udc/soft_connect"
                echo "fajita-lab test rebound" > /dev/kmsg
            fi
        else
            stable=
        fi
        case "$state" in
            "not attached"|"powered"|"default"|"addressed") misses=${misses}x ;;
            *) misses= ;;
        esac
        if [ "${#misses}" -ge 7 ] && [ "${#retries}" -lt 2 ]; then
            # Recheck just before disconnecting. Leave active or suspended links alone.
            if [ "$(cat "$udc/state")" = "$state" ]; then
                echo disconnect > "$udc/soft_connect" || exit 1
                sleep 1
                echo connect > "$udc/soft_connect" || exit 1
                retries=${retries}x
            fi
            misses=
        fi
        sleep 1
    done
) &
sleep 2
{
    echo FAJITA_LAB_BEGIN
    echo "model=$model"
    echo "kernel=$(uname -r)"
    echo storage=disabled
    for f in /sys/class/drm/card*-*/status /sys/class/input/input*/name /sys/class/thermal/thermal_zone*/type; do
        [ -r "$f" ] || continue
        echo "$f=$(cat "$f")"
    done
    /init drm || echo drm=unavailable
    echo FAJITA_LAB_END
} >/tmp/report
while :; do
    /bin/log-snapshot > /tmp/messages || :
    cat /tmp/report /tmp/messages > /dev/ttyGS0 || :
    sleep 1
done
