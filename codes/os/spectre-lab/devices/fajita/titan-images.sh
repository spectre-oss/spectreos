#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Produce matched images from a single verified early stage and ramdisk.
set -euo pipefail
cd "$(dirname "$0")"
w=$(realpath ../../../../../dist/os/spectre-lab/fajita)
out=$w/uboot61
log=$(mktemp "$out/titan.XXXXXXXX")
TITAN_CONTROL=1 PERIPHERALS=1 MEDIA_CHECK=1 NFC_COLD=0 bash uboot-image.sh --usb > "$log"
control=$(tail -1 "$log")
(cd "$control"; sha256sum --quiet -c SHA256SUMS; grep -aqF 'titan_observe.ordered' Image)
test -f "$control/cmdline"
trial=$(mktemp -d "$out/build.XXXXXXXX")
cd "$trial"
mkdir src
cp "$control/src/"{u-boot,u-boot-nodtb.bin,.config} src/
cp "$control/"{stage,Image,lab.gz,payload,stage.gz-dtb} .
sed 's/$/ titan_observe.ordered=1/' "$control/cmdline" > cmdline
mkbootimg --header_version 1 --base 0 --pagesize 4096 --kernel stage.gz-dtb --ramdisk payload --cmdline "$(cat cmdline)" --output boot.img
unpack_bootimg --boot_img boot.img --out unpacked >header.log
cmp unpacked/kernel stage.gz-dtb
cmp unpacked/ramdisk payload
grep -Fq "$(cat cmdline)" header.log
test "$(stat -c %s boot.img)" -lt 67108864
sha256sum boot.img > SHA256SUMS
tail -n +2 "$control/SHA256SUMS" >> SHA256SUMS
sha256sum --quiet -c SHA256SUMS
for dir in "$control" "$trial"; do
    echo "$(basename "$dir") $(head -1 "$dir/SHA256SUMS")"
done
