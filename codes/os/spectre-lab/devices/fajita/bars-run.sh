#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
sleep 14
for sensor in 376 371; do
    /bin/bars "$sensor" >/dev/kmsg
    result=$?
    echo "bars-exit $sensor $result" >/dev/kmsg
    sleep 1
    for device in /sys/bus/platform/devices/acb3000.camss /sys/bus/i2c/drivers/imx37[16]/*-0010; do
        [ -r "$device/power/runtime_status" ] || continue
        echo "bars-power $sensor ${device##*/} $(cat "$device/power/runtime_status")" >/dev/kmsg
    done
    [ "$result" -lt 128 ] || exit 1
done
