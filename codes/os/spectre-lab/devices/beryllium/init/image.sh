#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
src=$(realpath ..)
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
cd "$out"

python3 "$src/kernel/check_config.py" kernel/.config
cmp kernel/.config recheck/.config
grep -qx '7.4.0-rc4-beryllium-lab' kernel/include/config/kernel.release
gzip -dc kernel/arch/arm64/boot/Image.gz | cmp - kernel/arch/arm64/boot/Image
python3 "$src/kernel/check_dtb.py" kernel/scripts/dtc/dtc beryllium.dtb

tmp=$(mktemp -d "$out/image.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT

cat kernel/arch/arm64/boot/Image.gz beryllium.dtb > "$tmp/Image.gz-dtb"
cmdline='console=tty0 rdinit=/init panic=12 loglevel=5'
mkbootimg --header_version 0 --base 0 --pagesize 4096 --second_offset 0x00f00000 \
    --kernel "$tmp/Image.gz-dtb" --ramdisk lab.cpio.gz --cmdline "$cmdline" \
    --output "$tmp/boot.img"

size=$(stat -c %s "$tmp/boot.img")
test "$size" -lt 67108864

unpack_bootimg --boot_img "$tmp/boot.img" --out "$tmp/unpacked" >/dev/null
cmp "$tmp/Image.gz-dtb" "$tmp/unpacked/kernel"
cmp lab.cpio.gz "$tmp/unpacked/ramdisk"

mv "$tmp/boot.img" boot.img
sha256sum boot.img beryllium.dtb lab.cpio.gz kernel/{.config,arch/arm64/boot/Image.gz,System.map,vmlinux} > SHA256SUMS
sha256sum -c SHA256SUMS
echo "PASS Beryllium RAM boot.img ($size bytes)"
