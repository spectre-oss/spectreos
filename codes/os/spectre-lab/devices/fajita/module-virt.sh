#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
umask 077
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
v=$r/dist/os/evidence/sunfish-20261212/continuation/virt79
k=$w/module-virt
case ${1:-} in
    --control|--builtin|"") ;;
    *) exit 2 ;;
esac
mode=${1:---signed}
out=$w/module-test/${mode:2}
mkdir -p "$out"
exec 8>"$out.lock"
flock -n 8
build=(aarch64-linux-gnu-gcc -Wall -Wextra -Werror -static -Os -s)
"${build[@]}" module-init.c -o "$out/init"
"${build[@]}" audio-loop.c -o "$out/audio-loop"
cat >"$out/files" <<LIST
dir /dev 0755 0 0
dir /proc 0755 0 0
dir /sys 0755 0 0
nod /dev/console 0600 0 0 c 5 1
file /init $out/init 0755 0 0
file /audio-loop $out/audio-loop 0755 0 0
LIST
args='console=ttyAMA0 earlycon rdinit=/init panic=1'
case ${1:-} in
    --builtin)
        k=$w/combined
        (cd "$k"; sha256sum --quiet -c SHA256SUMS)
        python3 -B check_config.py "$k/.config"
        cmp "$w/uboot61/build.SMSxtjIW/Image" "$k/arch/arm64/boot/Image"
        log=$out/builtin.log
        args="$args -- builtin"
        ;;
    --control)
        k=$w/kernel
        (cd "$w"; sha256sum --quiet -c SHA256SUMS)
        cmp <(gzip -dc "$k/arch/arm64/boot/Image.gz") "$k/arch/arm64/boot/Image"
        log=$out/control.log
        ;;
    "")
        exec 9>"$k.lock"
        flock -n 9
        (cd "$k"; sha256sum --quiet -c SHA256SUMS)
        bash virt-inputs.sh modules | cmp - "$k/virt.inputs" || { echo "Rebuild with bash module-kernel.sh" >&2; exit 1; }
        python3 -B check_config.py "$w/combined/.config"
        python3 -B check_module_config.py "$w"
        for mod in unsigned btqca hci_uart nxp-nci nxp-nci_i2c ath10k_snoc snd-aloop; do
            echo "file /$mod.ko $k/signed/$mod.ko 0400 0 0" >>"$out/files"
        done
        log=$out/modules.log
        ;;
    *) exit 2 ;;
esac
"$w/kernel/scripts/gen_init_cpio" -t 0 "$out/files" | gzip -n -1 > "$out/initrd.gz"
LD_LIBRARY_PATH="$v/usr/lib" timeout 30 "$v/usr/bin/qemu-system-aarch64" \
    -M virt,gic-version=3 -cpu max -m 1024 -smp 2 -nodefaults -nic none \
    -display none -monitor none -serial stdio -no-reboot \
    -kernel "$k/arch/arm64/boot/Image" -initrd "$out/initrd.gz" \
    -append "$args" >"$log" 2>&1 || { tail -16 "$log"; exit 1; }
tr -d '\r' <"$log" >"$log.txt"
grep -E '^(module-test|pcm-)' "$log.txt"
if [[ ${1:-} == --control ]]; then
    grep -qx 'module-test start' "$log.txt"
    grep -qx '/unsigned.ko: No such file or directory' "$log.txt"
    grep -qx 'module-test FAIL' "$log.txt"
    echo "PASS empty initramfs module set rejected"
else
    if [[ ${1:-} == --builtin ]]; then
        grep -qx 'module-test built-in control' "$log.txt"
    else
        grep -qx 'module-test /unsigned.ko errno=129' "$log.txt"
        [[ $(grep -c '^module-test /.*\.ko errno=0$' "$log.txt") == 6 ]]
        [[ $(grep -c '^module-test registered ' "$log.txt") == 4 ]]
    fi
    [[ $(grep -c '^pcm-pass ' "$log.txt") == 6 ]]
    grep -qx 'pcm-complete' "$log.txt"
    grep -qx 'module-test PASS' "$log.txt"
fi
