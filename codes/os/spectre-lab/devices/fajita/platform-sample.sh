#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
cd /sys/devices/system/cpu || exit 1
# Only lower the CPU ceiling temporarily, one cluster at a time.
for p in cpufreq/policy0 cpufreq/policy4; do
    [ -d "$p" ] || continue
    (
        set -e
        cd "$p"
        low=$(cat scaling_min_freq)
        high=$(cat scaling_max_freq)
        [ "$low" -gt 0 ] && [ "$high" -gt "$low" ] || exit 1
        for phase in before limited restored; do
            case "$phase" in
                limited)
                    trap 'echo "$high" >scaling_max_freq' EXIT
                    echo "$low" >scaling_max_freq
                    sleep 1 ;;
                restored)
                    echo "$high" >scaling_max_freq
                    trap - EXIT
                    sleep 1 ;;
            esac
            count=unknown
            if [ -r stats/total_trans ]; then count=$(cat stats/total_trans); fi
            echo "scale ${p##*/} $phase khz=$(cat scaling_cur_freq) min=$low max=$(cat scaling_max_freq) transitions=$count governor=$(cat scaling_governor)" >/dev/kmsg
        done
    )
done
for z in /sys/class/thermal/thermal_zone*; do
    [ -r "$z/policy" ] || continue
    echo "zone $(cat "$z/type") governor=$(cat "$z/policy") mode=$(cat "$z/mode")" >/dev/kmsg
done
for c in /sys/class/thermal/cooling_device*; do
    [ -r "$c/type" ] || continue
    echo "cooling $(cat "$c/type") state=$(cat "$c/cur_state") max=$(cat "$c/max_state")" >/dev/kmsg
done
for sample in 1 2 3; do
    for p in cpufreq/policy*; do
        [ -d "$p" ] || continue
        echo "platform $sample ${p##*/} driver=$(cat "$p/scaling_driver") cpus=$(cat "$p/affected_cpus") khz=$(cat "$p/scaling_cur_freq") min=$(cat "$p/scaling_min_freq") max=$(cat "$p/scaling_max_freq")" >/dev/kmsg
    done
    for f in cpu[0-7]/cpuidle/state*/time /sys/class/thermal/thermal_zone*/temp; do
        [ -r "$f" ] || continue
        echo "platform $sample $f=$(cat "$f")" >/dev/kmsg
    done
    sleep 6
done
