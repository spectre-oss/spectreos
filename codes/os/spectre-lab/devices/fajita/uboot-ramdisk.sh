#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Sourced from uboot-image.sh inside the private build directory.
# Changes here regenerate the ramdisk and header on every build.
cd tree
if [[ ${COMBINED_CHECK:-0} == 1 ]]; then
    [[ ${MEDIA_CHECK:-0}${NFC_COLD:-0}${AUDIO_CHECK:-0}${DUAL_CAMERA:-0}${NGD_ORDER:-0} == 00000 ]]
    BOARD_SAMPLE=1 SNOC_CHECK=1 WCN_ROM=1 WCN_POWER=1
    BT_IDENTIFY=1 WIRELESS_CHECK=1 PERIPHERALS=1
fi
lookup_src=wlfw.c
if [[ ${BOARD_SAMPLE:-0} == 1 ]]; then
    [[ ${SNOC_CHECK:-0} == 1 ]]
    lookup_src=services.c
fi
if [[ ${SNOC_CHECK:-0} == 1 ]]; then
    [[ ${WCN_ROM:-0} == 1 ]]
    mkdir -p bin
    aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "$j/$lookup_src" -o bin/wlfw
fi
wireless_kernel=$w/wireless-kernel
if [[ ${WCN_POWER:-0} == 1 ]]; then
    [[ ${BT_IDENTIFY:-0} == 1 ]]
    wireless_kernel=$w/wcn-kernel
    sed 's/^# CONFIG_POWER_SEQUENCING_QCOM_WCN is not set$/CONFIG_POWER_SEQUENCING_QCOM_WCN=y/' "$w/wireless-kernel/.config" | cmp - "$wireless_kernel/.config"
    grep -Fx CONFIG_POWER_SEQUENCING_QCOM_WCN=y "$wireless_kernel/.config"
fi
if [[ ${WCN_ROM:-0} == 1 ]]; then
    [[ ${WCN_POWER:-0} == 1 ]]
    wireless_kernel=$w/wcn-rom
    if [[ ${BOARD_SAMPLE:-0} == 1 ]]; then
        wireless_kernel=$w/wcn-board
        if [[ ${COMBINED_CHECK:-0} != 1 ]]; then
            grep -aq 'lab-board size=' "$wireless_kernel/arch/arm64/boot/Image"
        fi
    fi
    if [[ ${COMBINED_CHECK:-0} == 1 ]]; then
        wireless_kernel=$w/combined
        python3 -B "$j/check_combined.py" "$w"
    else
        cmp "$w/wcn-kernel/.config" "$wireless_kernel/.config"
    fi
    grep -aq 'WCN3990 ROM shutdown returned from power-off' "$wireless_kernel/arch/arm64/boot/Image"
fi
if [[ ${BT_IDENTIFY:-0} == 1 ]]; then
    [[ ${WIRELESS_CHECK:-0}${PERIPHERALS:-0} == 11 && $1 == --usb ]]
    mkdir -p bin lib/firmware
    cp -L /lib/firmware/regulatory.db{,.p7s} lib/firmware/
    python3 -B "$j/regdb-check.py" "$w" lib/firmware "$wireless_kernel"
    aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "$j/regdb-reload.c" -o bin/regdb-reload
fi
gzip -dc "$w/lab.cpio.gz" | cpio --quiet -id --no-absolute-filenames
cmp lab "$j/inventory.sh"
sed -i '/^echo 0x0104/a echo full-speed > "$g/max_speed"
 /echo FAJITA_LAB_BEGIN/a\    for arg in $(cat /proc/cmdline); do case "$arg" in lab_stage=*|lab_map=*) echo "$arg";; esac; done' lab
if [[ ${1:-} == --sleep ]]; then
    cp "$w/sleep/"{A,B}.raw .
    cp "$w/sleep/display-test" bin/display-test
    sed -i '/^mount -t configfs/i /bin/display-test > /dev/kmsg 2>\&1 \&' lab
    grep -Fx '/bin/display-test > /dev/kmsg 2>&1 &' lab
elif [[ ${1:-} == --display ]]; then
    cp "$w/power/"{A,B}.raw .
    aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s -DPOWER_LAB -DBRIGHTNESS_LAB "$j/display.c" -o bin/display-test
    sed -i '/^mount -t configfs/i /bin/display-test > /dev/kmsg 2>\&1 \&' lab
    grep -Fx '/bin/display-test > /dev/kmsg 2>&1 &' lab
fi
if [[ ${1:-} == --usb-high* ]]; then
    sed -i 's/^echo full-speed > /echo high-speed > /' lab
    grep -Fx 'echo high-speed > "$g/max_speed"' lab
fi
if [[ ${1:-} == --usb-high-observe ]]; then
    cp "$j/observe.sh" observe.sh
    sh -n observe.sh
    python3 -B "$j/test_observe.py" "$r/dist/os/evidence/sunfish-20261212/continuation/usr/bin/qemu-aarch64-static" "$PWD/bin/busybox" observe.sh
    sed -i '/^mount -t configfs/i /bin/sh /observe.sh' lab
    grep -Fx '/bin/sh /observe.sh' lab
fi
if [[ ${PERIPHERALS:-0} == 1 ]]; then
    [[ ${1:-} == --usb ]]
    cp "$j/peripherals.sh" peripherals.sh
    if [[ ${WIRELESS_CHECK:-0} == 1 ]]; then
        [[ ${MEDIA_CHECK:-0}${NFC_COLD:-0}${AUDIO_CHECK:-0}${DUAL_CAMERA:-0}${NGD_ORDER:-0} == 00000 ]]
        sed -i "/^    sleep 6$/r $j/wireless-sample.sh" peripherals.sh
        grep -F 'wireless $sample' peripherals.sh
    fi
    if [[ ${AUDIO_CHECK:-0} == 1 || ${COMBINED_CHECK:-0} == 1 ]]; then
        [[ ${MEDIA_CHECK:-0} == 0 && ${NFC_COLD:-0} == 0 && ${DUAL_CAMERA:-0} == 0 ]]
        aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "$j/audio-loop.c" -o bin/audio-loop
        cp "$j/audio-run.sh" audio-run.sh
        sed -i '/^mount -t configfs/i /bin/sh /audio-run.sh \&' lab
    fi
    if [[ ${DUAL_CAMERA:-0} == 1 ]]; then
        aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "$j/media-graph.c" -o bin/media-graph
        cp "$j/graph-sample.sh" graph-sample.sh
        if [[ ${BARS:-0} == 1 ]]; then
            echo "$(cat "$j/bars-kernel.sha256")  $w/media-kernel/arch/arm64/boot/Image" | sha256sum --quiet -c -
            grep -aq "bars verified before stream" "$w/media-kernel/arch/arm64/boot/Image"
            aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "$j/bars.c" -o bin/bars
            cp "$j/bars-run.sh" bars-run.sh
            sed -i '/^mount -t configfs/i /bin/sh /bars-run.sh \&' lab
        fi
        sed -i '/^mount -t configfs/i /bin/sh /graph-sample.sh \&' lab
    fi
    sh -n peripherals.sh
    if [[ ${NGD_ORDER:-0} == 1 || ${COMBINED_CHECK:-0} == 1 ]]; then
        sed -i "/^    sleep 6$/r $j/ngd-sample.sh" peripherals.sh
        grep -F "ngd-state" peripherals.sh
        sh -n peripherals.sh
    fi
    if [[ ${BT_IDENTIFY:-0} == 1 ]]; then
        sed -i '/^    sleep 6$/a\    if [ "$sample" = 1 ]; then /bin/regdb-reload >/dev/kmsg; fi' peripherals.sh
        sh -n peripherals.sh
    fi
    if [[ ${SNOC_CHECK:-0} == 1 ]]; then
        sed -i '/^    sleep 6$/a\    /bin/wlfw "$sample" >/dev/kmsg' peripherals.sh
        sh -n peripherals.sh
    fi
    python3 -B "$j/test_peripherals.py" "$r/dist/os/evidence/sunfish-20261212/continuation/usr/bin/qemu-aarch64-static" "$PWD/bin/busybox" peripherals.sh
    sed -i '/^mount -t configfs/i /bin/sh /peripherals.sh \&' lab
    grep -Fx '/bin/sh /peripherals.sh &' lab
fi
if [[ ${1:-} == --usb* ]]; then
    aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s "$j/usb-export.c" -o bin/usb-export
    python3 -c 'import hashlib; print(hashlib.shake_256(b"Fajita Lab USB v1").hexdigest(2048))' > fixture
    sed -i '/^    echo FAJITA_LAB_END$/d; /^} >\/tmp\/report$/q' lab
    grep -Fx '} >/tmp/report' lab
    if [[ $1 == --usb-platform ]]; then
        cp "$j/platform-sample.sh" platform-sample.sh
        sh -n platform-sample.sh
        sed -i '/^    echo FAJITA_LAB_BEGIN/i /bin/sh /platform-sample.sh \&' lab
    fi
    if [[ $1 == --usb-reconnect ]]; then
        # Quiesce writes before soft_connect. Allow ACM to reopen before replay.
        sed -i '/echo "fajita-lab test disconnect"/i\                : > /tmp/hold-export\n                sleep 1
        /echo "fajita-lab test rebound"/a\                while [ "$(cat "$udc/state")" != configured ]; do sleep 1; done\n                sleep 1\n                : > /tmp/resume-export' lab
        sed '/^while :; do$/a\    while [ -e /tmp/hold-export ] \&\& [ ! -e /tmp/resume-export ]; do /bin/usb-export; done' "$j/usb-export.sh" >> lab
        grep -F '/tmp/hold-export' lab
        grep -F '/tmp/resume-export' lab
    else
        cat "$j/usb-export.sh" >> lab
    fi
fi
sh -n lab
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 > ../lab.gz
cd ..
mkdir check
(cd check; gzip -dc ../lab.gz | cpio --quiet -id --no-absolute-filenames)
diff --no-dereference -qr tree check
k=$w/kernel
if [[ ${PERIPHERALS:-0} == 1 || ${1:-} == --usb-platform || ${1:-} == --usb-high* || ${1:-} == --sleep ]]; then
    k=$w/platform-kernel
    (cd "$k"; sha256sum --quiet -c SHA256SUMS)
    sed 's/^# CONFIG_QCOM_LMH is not set$/CONFIG_QCOM_LMH=y/' "$w/kernel/.config" | cmp - "$k/.config"
    grep -Fx CONFIG_QCOM_LMH=y "$k/.config"
fi
if [[ ${NFC_COLD:-0} == 1 ]]; then
    [[ ${PERIPHERALS:-0} == 1 && $1 == --usb ]]
    k=$w/nfc-kernel
    (cd "$k"; sha256sum --quiet -c SHA256SUMS)
    python3 -B "$j/check_config.py" "$k/.config"
    python3 - "$w/platform-kernel/.config" "$k/.config" <<'PY'
from pathlib import Path
import sys
def config(path):
    return {s for s in Path(path).read_text().splitlines() if s.startswith("CONFIG_")}
expected = config(sys.argv[1]) | {"CONFIG_" + opt + "=y" for opt in (
    "NFC", "NFC_NCI", "NFC_NXP_NCI", "NFC_NXP_NCI_I2C")}
delta = expected ^ config(sys.argv[2])
if delta:
    raise SystemExit(f"Unexpected NFC config delta {delta}")
print("PASS NFC-only additions to LMH")
PY
fi
if [[ ${MEDIA_CHECK:-0} == 1 ]]; then
    [[ ${PERIPHERALS:-0} == 1 && ${NFC_COLD:-0} == 0 && $1 == --usb ]]
    k=$w/media-kernel
    (cd "$k"; sha256sum --quiet -c SHA256SUMS)
    python3 -B "$j/check_config.py" "$k/.config"
    "${PYTHON:-$r/dist/os/evidence/sunfish-20261212/venv/bin/python}" -B "$j/check_media.py" "$w"
fi
if [[ ${AUDIO_CHECK:-0} == 1 ]]; then
    [[ ${PERIPHERALS:-0} == 1 && $1 == --usb ]]
    k=$w/audio-kernel
    if [[ ${NGD_ORDER:-0} == 1 ]]; then
        k=$w/audio-ngd
        cmp "$w/audio-kernel/.config" "$k/.config"
        grep -aq "ngd-lab QMI lookup registration" "$k/arch/arm64/boot/Image"
    fi
    (cd "$k"; sha256sum --quiet -c SHA256SUMS)
    python3 -B "$j/check_config.py" "$k/.config"
    "$r/dist/os/evidence/sunfish-20261212/venv/bin/python" -B "$j/check_audio.py" "$w"
fi

if [[ ${WIRELESS_CHECK:-0} == 1 ]]; then
    [[ ${PERIPHERALS:-0} == 1 && $1 == --usb ]]
    k=$wireless_kernel
    (cd "$k"; sha256sum --quiet -c SHA256SUMS)
    python3 -B "$j/check_config.py" "$k/.config"
    for opt in BT_HCIUART_QCA BT_HCIUART_SERDEV BT_QCA ATH10K_SNOC MAC80211 CFG80211; do
        grep -Fx "CONFIG_$opt=y" "$k/.config"
    done
fi
