#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Read registration metadata only. Never open a device node.
for sample in 1 2; do
    sleep 6
    for group in class/input bus/iio/devices class/sound class/ieee80211 class/bluetooth class/remoteproc class/wwan class/gnss class/nfc class/video4linux class/media bus/slimbus/devices bus/qrtr/devices; do
        count=
        exists=no
        [ ! -d "/sys/$group" ] || exists=yes
        for dev in /sys/"$group"/*; do
            [ -e "$dev" ] || continue
            case "$group/${dev##*/}" in
                class/input/input*|bus/iio/devices/iio:device*)
                    if [ -r "$dev/name" ]; then
                        echo "binding $sample $group ${dev##*/} name=$(cat "$dev/name")" >/dev/kmsg
                    fi ;;
                class/input/*) continue ;;
            esac
            count=${count}x
        done
        echo "bindings $sample $group present=$exists count=${#count}" >/dev/kmsg
    done
    for nfc in /sys/class/nfc/nfc*; do
        [ -d "$nfc/device/of_node" ] || continue
        compatible=$(tr '\000' ',' < "$nfc/device/of_node/compatible")
        bound=no
        if grep -qx 'DRIVER=nxp-nci_i2c' "$nfc/device/uevent"; then bound=yes; fi
        address=no
        for client in /sys/bus/i2c/devices/*-0028; do
            if [ -e "$client" ] && [ "$client" -ef "$nfc/device" ]; then address=yes; fi
        done
        echo "nfc-bind $sample ${nfc##*/} compatible=$compatible driver=$bound addr28=$address" >/dev/kmsg
    done
    for drv in i2c/drivers/imx371 i2c/drivers/imx376 i2c/drivers/imx519 i2c/drivers/lc898217xc platform/drivers/spmi-haptics; do
        [ -d "/sys/bus/$drv" ] || continue
        echo "registered $sample ${drv##*/}" >/dev/kmsg
    done
    for drv in sdm845-camcc i2c-qcom-cci; do
        for parent in /sys/bus/platform/drivers/"$drv"/*; do
            [ -d "$parent/of_node" ] || continue
            echo "bound $sample $drv ${parent##*/}" >/dev/kmsg
        done
    done
    for adapter in /sys/bus/i2c/devices/i2c-*; do
        [ -r "$adapter/name" ] || continue
        if [ "$(cat "$adapter/name")" = Qualcomm-CCI ]; then
            echo "cci $sample ${adapter##*/}" >/dev/kmsg
        fi
    done
    echo "bindings $sample complete" >/dev/kmsg
done
