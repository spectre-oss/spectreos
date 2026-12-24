#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
v=$r/dist/os/evidence/sunfish-20261212/continuation/virt79
k=$w/wake-virt
exec 9>"$w/wake-virt-src.lock"
flock -s -n 9
exec 8>"$k/guest.lock"
flock -n 8
(cd "$k"; sha256sum --quiet -c SHA256SUMS)
bash virt-inputs.sh wake | cmp - "$k/virt.inputs" || { echo "Rebuild with bash serial-wake.sh --virt" >&2; exit 1; }
aarch64-linux-gnu-gcc -Wall -Wextra -Werror -static -Os -s wake-virt.c -o "$k/wake-init"
printf 'dir /dev 0755 0 0\ndir /sys 0755 0 0\nnod /dev/console 0600 0 0 c 5 1\nfile /init %s/wake-init 0755 0 0\n' "$k" >"$k/list"
"$w/kernel/scripts/gen_init_cpio" -t 0 "$k/list" | gzip -n -1 >"$k/initrd.gz"
for profile in wake-control wake-virt; do
    root=$w/$profile
    log=$root/test.log
    (cd "$root"; sha256sum --quiet -c SHA256SUMS)
    grep -aq 'wake-probe controller request' "$root/arch/arm64/boot/Image"
    LD_LIBRARY_PATH="$v/usr/lib" timeout 18 "$v/usr/bin/qemu-system-aarch64" \
        -M virt,gic-version=3 -cpu max -m 1024 -smp 2 -nodefaults -nic none \
        -display none -monitor none -serial stdio -no-reboot \
        -kernel "$root/arch/arm64/boot/Image" -initrd "$k/initrd.gz" \
        -append 'console=ttyAMA0 earlycon rdinit=/init panic=1' >"$log" 2>&1
    grep -E 'wake-test|wake-fail|unarmed wake|wake-probe' "$log"
    grep -q '^wake-test PASS' "$log"
    if [[ $profile == wake-control ]]; then
        grep -q 'wake-probe controller request' "$log"
        if grep -q 'unarmed wake deferred' "$log"; then exit 1; fi
    else
        grep -q 'fajita-lab ACM unarmed wake deferred' "$log"
        if grep -q 'wake-probe controller request' "$log"; then exit 1; fi
    fi
done
