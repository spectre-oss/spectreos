#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
src=$PWD
out=$(realpath ../../../../../dist/os/spectre-lab/fajita)
cd "$out"
python3 "$src/check_config.py" kernel/.config
cmp kernel/.config recheck/.config
grep -qx '7.4.0-rc4-fajita-lab' kernel/include/config/kernel.release
gzip -dc kernel/arch/arm64/boot/Image.gz | cmp - kernel/arch/arm64/boot/Image
tmp=$(mktemp -d "$out/image.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
cat kernel/arch/arm64/boot/Image.gz fajita.dtb > "$tmp/Image.gz-dtb"
cmdline='console=tty0 rdinit=/init panic=12 loglevel=5'
case "${1:-}" in
    "") ;;
    --test-reconnect) cmdline+=" lab_reconnect=1" ;;
    *) exit 2 ;;
esac
mkbootimg --header_version 1 --base 0 --pagesize 4096 --kernel "$tmp/Image.gz-dtb" \
    --ramdisk lab.cpio.gz --cmdline "$cmdline" --output "$tmp/boot.img"
test "$(stat -c %s "$tmp/boot.img")" -lt 67108864
unpack_bootimg --boot_img "$tmp/boot.img" --out "$tmp/unpacked"
cmp "$tmp/Image.gz-dtb" "$tmp/unpacked/kernel"
cmp lab.cpio.gz "$tmp/unpacked/ramdisk"
mkdir "$tmp/check"
(cd "$tmp/check"; gzip -dc ../unpacked/ramdisk | cpio --quiet -id --no-absolute-filenames)
cmp "$src/inventory.sh" "$tmp/check/lab"
cmp tools/busybox-1.37.0/busybox "$tmp/check/bin/busybox"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s "$src"/../../common/init/{init,drm}.c -o "$tmp/init"
cmp "$tmp/init" "$tmp/check/init"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s "$src/log-snapshot.c" -o "$tmp/log-snapshot"
cmp "$tmp/log-snapshot" "$tmp/check/bin/log-snapshot"
test "$(find "$tmp/check" -type f | wc -l)" = 4
test "$(readlink "$tmp/check/bin/sh")" = busybox
if [[ "${1:-}" == --test-reconnect ]]; then
    mv "$tmp/boot.img" reconnect.img
    sha256sum reconnect.img
    exit 0
fi
mv "$tmp/boot.img" boot.img
sha256sum boot.img fajita.dtb lab.cpio.gz kernel/{.config,arch/arm64/boot/Image.gz,System.map,vmlinux} > SHA256SUMS
sha256sum -c SHA256SUMS
