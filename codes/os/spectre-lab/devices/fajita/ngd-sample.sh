    dev=/sys/bus/platform/devices/qcom,slim-ngd.1
    bound=0
    runtime=missing
    if grep -qx 'DRIVER=qcom,slim-ngd' "$dev/uevent"; then bound=1; fi
    if [ -r "$dev/power/runtime_status" ]; then runtime=$(cat "$dev/power/runtime_status"); fi
    echo "ngd-state $sample bound=$bound runtime=$runtime" >/dev/kmsg
    for node in /sys/bus/platform/devices/*ngd*; do
        [ -d "$node" ] || continue
        echo "ngd-node $sample ${node##*/}" >/dev/kmsg
    done
