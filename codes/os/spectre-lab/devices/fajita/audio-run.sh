#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
sleep 3
for driver in platform/msm-snd-sdm845 platform/wcd934x-codec slimbus/wcd934x-slim; do
    root=/sys/bus/${driver%/*}/drivers/${driver#*/}
    if [ -d "$root" ]; then
        echo "audio-driver $driver" >/dev/kmsg
    fi
done
for card in /sys/class/sound/card*; do
    [ -r "$card/id" ] || continue
    echo "audio-card ${card##*/} $(cat "$card/id")" >/dev/kmsg
done
/bin/audio-loop >/dev/kmsg
echo "pcm-result $?" >/dev/kmsg
