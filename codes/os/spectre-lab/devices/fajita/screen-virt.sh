#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
v=$r/dist/os/evidence/sunfish-20261212/continuation/virt79
k=$w/slider-virt
out=$w/screen-virt
mkdir -p "$out"
exec 9>"$k.lock"
flock -s -w 20 9
exec 8>"$out/guest.lock"
flock -n 8
(cd "$k"; sha256sum --quiet -c SHA256SUMS)
bash virt-inputs.sh slider | cmp - "$k/virt.inputs"
LD_LIBRARY_PATH="$v/usr/lib" timeout 10 "$v/usr/bin/qemu-system-aarch64" \
    -M "virt,gic-version=3,dumpdtb=$out/base.dtb" -cpu max -m 1024 -smp 2 \
    -nodefaults -nic none -display none -monitor none -serial stdio
python3 -B slider-virt-tree.py "$w" "$out"
aarch64-linux-gnu-gcc -Wall -Wextra -Werror -static -Os -s screen-virt.c -o "$out/init"
printf 'dir /dev 0755 0 0\ndir /proc 0755 0 0\ndir /sys 0755 0 0\nnod /dev/console 0600 0 0 c 5 1\nfile /init %s/init 0755 0 0\n' "$out" >"$out/list"
"$w/kernel/scripts/gen_init_cpio" -t 0 "$out/list" | gzip -n -1 >"$out/initrd.gz"
LD_LIBRARY_PATH="$v/usr/lib" timeout 18 "$v/usr/bin/qemu-system-aarch64" \
    -M virt,gic-version=3 -cpu max -m 1024 -smp 2 -nodefaults -nic none \
    -display none -monitor none -serial stdio -no-reboot \
    -dtb "$out/switch.dtb" -kernel "$k/arch/arm64/boot/Image" -initrd "$out/initrd.gz" \
    -append 'console=ttyAMA0 earlycon rdinit=/init panic=1' >"$out/log" 2>&1
grep -E 'screen-test|wake-fail' "$out/log"
grep -q '^screen-test PASS' "$out/log"
