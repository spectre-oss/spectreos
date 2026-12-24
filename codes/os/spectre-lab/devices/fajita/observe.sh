#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Run after the storage guard and before binding the temporary gadget.
control=/proc/dynamic_debug/control
if [ -w "$control" ]; then
    for func in composite_suspend composite_resume; do
        echo "func $func +p" > "$control" || continue
        if grep -q "]$func =p" "$control"; then
            echo "lab-observe enabled $func" > /dev/kmsg
        fi
    done
fi
root=/sys/firmware/devicetree/base/soc@0
for node in camss@acb3000 cci@ac4a000 video-codec@aa00000; do
    path=$root/$node
    status=missing
    if [ -d "$path" ]; then
        status=okay
        if [ -r "$path/status" ]; then status=$(tr -d '\000' < "$path/status"); fi
    fi
    echo "lab-observe $node status=$status" >/dev/kmsg
done
for class in video4linux media; do
    count=
    for dev in /sys/class/"$class"/*; do
        [ -e "$dev" ] || continue
        count=${count}x
    done
    echo "lab-observe $class count=${#count}" >/dev/kmsg
done
