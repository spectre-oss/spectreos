#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
v=$r/dist/os/evidence/sunfish-20261212/continuation/virt79
k=$w/slider-virt
exec 9>"$k.lock"
flock -s -n 9
exec 8>"$k/guest.lock"
flock -n 8
(cd "$k"; sha256sum --quiet -c SHA256SUMS)
bash virt-inputs.sh slider | cmp - "$k/virt.inputs" || { echo "Rebuild with bash slider-kernel.sh --virt" >&2; exit 1; }
aarch64-linux-gnu-gcc -Wall -Wextra -Werror -static -Os -s slider-virt.c -o "$k/switch-init"
qemu() {
    LD_LIBRARY_PATH="$v/usr/lib" timeout 15 "$v/usr/bin/qemu-system-aarch64" \
      -M "virt,gic-version=3$1" -cpu max -m 1024 -smp 2 -nodefaults -nic none \
      -display none -monitor none -serial stdio -no-reboot "${@:2}"
}
qemu ",dumpdtb=$k/base.dtb"
python3 -B slider-virt-tree.py "$w"
printf 'dir /dev 0755 0 0\ndir /proc 0755 0 0\ndir /sys 0755 0 0\nnod /dev/console 0600 0 0 c 5 1\nfile /init %s/switch-init 0755 0 0\n' "$k" >"$k/list"
"$w/kernel/scripts/gen_init_cpio" -t 0 "$k/list" | gzip -n -1 >"$k/initrd.gz"
qemu "" -kernel "$k/arch/arm64/boot/Image" -dtb "$k/switch.dtb" -initrd "$k/initrd.gz" \
    -append 'console=ttyAMA0 earlycon rdinit=/init panic=1' >"$k/test.log" 2>&1
tr -d '\r' <"$k/test.log" | grep -E '^switch-|^slider-'
grep -q '^switch-test PASS' "$k/test.log"
