#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Build RAM-only display-OFF parking image for Xiaomi Pocophone F1 (beryllium).
set -euo pipefail
cd "$(dirname "$0")"
src=$(realpath ..)
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
sout="$out/screen"

python3 "$src/kernel/check_config.py" "$out/kernel/.config"
python3 "$src/kernel/check_dtb.py" "$out/kernel/scripts/dtc/dtc" "$out/beryllium.dtb"
test -f "$out/kernel/arch/arm64/boot/Image.gz"

mkdir -p "$sout"
tmp=$(mktemp -d "$sout/build.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp/rd"/{bin,dev,sys,proc,tmp,run}
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    screen-init.c -o "$tmp/rd/init"

readelf -h "$tmp/rd/init" | grep -q 'Machine:.*AArch64'
if readelf -l "$tmp/rd/init" | grep -q INTERP; then
    echo "ERROR: dynamically linked binary in screen initramfs" >&2
    exit 1
fi

(
    cd "$tmp/rd"
    find . -exec touch -h -d @0 {} +
    find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 > "$tmp/screen.cpio.gz"
)

cat "$out/kernel/arch/arm64/boot/Image.gz" "$out/beryllium.dtb" > "$tmp/Image.gz-dtb"
cmdline='console=tty0 rdinit=/init panic=12 loglevel=4 screen_park=1'
mkbootimg --header_version 0 --base 0 --pagesize 4096 --second_offset 0x00f00000 \
    --kernel "$tmp/Image.gz-dtb" --ramdisk "$tmp/screen.cpio.gz" --cmdline "$cmdline" \
    --output "$tmp/screen-boot.img"

size=$(stat -c %s "$tmp/screen-boot.img")
test "$size" -lt 67108864

unpack_bootimg --boot_img "$tmp/screen-boot.img" --out "$tmp/unpacked" >/dev/null
cmp "$tmp/Image.gz-dtb" "$tmp/unpacked/kernel"
cmp "$tmp/screen.cpio.gz" "$tmp/unpacked/ramdisk"

mv "$tmp/screen.cpio.gz" "$sout/screen.cpio.gz"
mv "$tmp/screen-boot.img" "$sout/screen-boot.img"
(
    cd "$sout"
    sha256sum screen-boot.img screen.cpio.gz > SHA256SUMS
    sha256sum -c SHA256SUMS
)
echo "PASS Beryllium screen-off park image ($size bytes, sha256=$(sha256sum "$sout/screen-boot.img" | awk '{print $1}'))"
