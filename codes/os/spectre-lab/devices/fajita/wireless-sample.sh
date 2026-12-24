    for driver in serial/hci_uart_qca platform/ath10k_snoc; do
        directory=/sys/bus/${driver%/*}/drivers/${driver#*/}
        registered=0
        bound=0
        [ ! -d "$directory" ] || registered=1
        for device in "$directory"/*; do
            [ -L "$device" ] && [ -L "$device/driver" ] || continue
            bound=1
        done
        echo "wireless $sample $driver registered=$registered bound=$bound" >/dev/kmsg
    done
