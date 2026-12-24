#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
for sample in 1 2; do
    sleep 6
    /bin/media-graph "$sample" >/dev/kmsg
    echo "graph-result $sample $?" >/dev/kmsg
    for device in /sys/bus/platform/devices/acb3000.camss /sys/bus/i2c/drivers/imx37[16]/*-0010; do
        [ -r "$device/power/runtime_status" ] || continue
        echo "graph-power $sample ${device##*/} $(cat "$device/power/runtime_status")" >/dev/kmsg
    done
done
