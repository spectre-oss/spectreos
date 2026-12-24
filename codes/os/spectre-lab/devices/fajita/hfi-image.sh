#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath ../../../../..)
lab="$root/dist/os/spectre-lab/fajita"
out="$lab/hfi"
(cd "$lab"; sha256sum --quiet -c SHA256SUMS)
python3 -B check_config.py "$lab/kernel/.config"
"${PYTHON:-$root/dist/os/evidence/sunfish-20261212/venv/bin/python}" -B test_profile.py "$lab/fajita.dtb"
bash firmware/build.sh "$out"
tmp=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/tree" "$tmp/check"
src=$PWD
cd "$tmp/tree"
gzip -dc "$lab/lab.cpio.gz" | cpio --quiet -id --no-absolute-filenames
cmp lab "$src/inventory.sh"
install -m 755 "$out/hfi-test" bin/hfi-test
# Start after board and storage checks. Keep the CPU self-test separate from USB.
sed -i '/^mount -t configfs/i /bin/hfi-test > /dev/kmsg 2>\&1 \&
/^echo 0x0104/a echo full-speed > "$g/max_speed"' lab
grep -Fx '/bin/hfi-test > /dev/kmsg 2>&1 &' lab
grep -Fx 'echo full-speed > "$g/max_speed"' lab
sh -n lab
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 >"$tmp/hfi.cpio.gz"
cd "$tmp"
cat "$lab/kernel/arch/arm64/boot/Image.gz" "$lab/fajita.dtb" > Image.gz-dtb
mkbootimg --header_version 1 --base 0 --pagesize 4096 --kernel Image.gz-dtb \
    --ramdisk hfi.cpio.gz --cmdline 'console=tty0 rdinit=/init panic=12 loglevel=5' --output boot.img
test "$(stat -c %s boot.img)" -lt 67108864
unpack_bootimg --boot_img boot.img --out unpacked
cmp Image.gz-dtb unpacked/kernel
cmp hfi.cpio.gz unpacked/ramdisk
(cd check; gzip -dc ../unpacked/ramdisk | cpio --quiet -id --no-absolute-filenames)
diff --no-dereference -qr tree check
cmp "$out/hfi-test" check/bin/hfi-test
test "$(find check -type f | wc -l)" = 5
mv boot.img hfi.cpio.gz "$out/"
cd "$out"
sha256sum boot.img hfi.cpio.gz hfi-test hfi-1.o linux_fixture.h > SHA256SUMS
sha256sum -c SHA256SUMS
head -1 SHA256SUMS
