#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
case ${1:-} in
    --virt) m=$w/wake-virt-src; k=$w/wake-virt ;;
    "") m=$w/serial-wake; k=$w/wake-kernel ;;
    *) exit 2 ;;
esac
src=$w/mainline/drivers/usb/gadget/function
exec 9>"$m.lock"
flock -n 9
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
mkdir -p "$m"
for f in Makefile u_serial.h; do
    cmp -s "$src/$f" "$m/$f" || cp "$src/$f" "$m/"
done
patch -s --fuzz=0 -o "$m/new.c" "$src/u_serial.c" < serial-wake.patch
cmp -s "$m/new.c" "$m/u_serial.c" || cp "$m/new.c" "$m/u_serial.c"
sed -n '/^static int gserial_wakeup_host(/,/^}/p' "$m/u_serial.c" > "$m/wake.inc"
aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -I"$m" test_serial_wake.c -o "$m/test-wake"
"$tools/continuation/usr/bin/qemu-aarch64-static" "$m/test-wake"
(cd "$w"; sha256sum --quiet -c SHA256SUMS)
if [[ ! -d $k ]]; then cp -a "$w/kernel" "$k"; fi
cmp "$w/kernel/.config" "$k/.config"
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
"${build[@]}" M="$m" u_serial.o
extra=
if [[ ${1:-} == --virt ]]; then
    for f in class/cdc-acm.c class/cdc-acm.h; do
        cmp -s "$w/mainline/drivers/usb/$f" "$m/${f##*/}" || cp "$w/mainline/drivers/usb/$f" "$m/"
    done
    sed '/^static int dummy_wakeup(/,/^}/{
        /struct dummy_hcd.*\*dum_hcd;/a\	pr_info("wake-probe controller request\\n");
    }' "$w/mainline/drivers/usb/gadget/udc/dummy_hcd.c" >"$m/probe.c"
    [[ $(grep -c 'wake-probe controller request' "$m/probe.c") == 1 ]]
    cmp -s "$m/probe.c" "$m/dummy_hcd.c" || cp "$m/probe.c" "$m/dummy_hcd.c"
    "${build[@]}" M="$m" dummy_hcd.o cdc-acm.o
    extra="$m/dummy_hcd.o $m/cdc-acm.o"
    control=$w/wake-control
    if [[ ! -d $control ]]; then cp -a "$w/kernel" "$control"; fi
    make -s -C "$w/mainline" O="$control" ARCH=arm64 LLVM=1 -j8 \
        KBUILD_VMLINUX_OBJS="built-in.a $extra arch/arm64/lib/lib.a lib/lib.a" Image
    cmp "$w/kernel/.config" "$control/.config"
    (cd "$control"; sha256sum .config arch/arm64/boot/Image >SHA256SUMS)
fi
cd "$k"
if [[ ! -f wake.a || built-in.a -nt wake.a || $m/u_serial.o -nt wake.a ]]; then
    mapfile -t all < <(llvm-ar t built-in.a)
    obj=drivers/usb/gadget/function/u_serial.o
    [[ $(printf '%s\n' "${all[@]}" | grep -Fxc "$obj") == 1 ]]
    all=("${all[@]/#$obj/$m\/u_serial.o}")
    llvm-ar cDPrST wake.next.a "${all[@]}"
    mv wake.next.a wake.a
fi
cmp <(llvm-ar t built-in.a | sed "s|^drivers/usb/gadget/function/u_serial\\.o$|$m/u_serial.o|") <(llvm-ar t wake.a)
"${build[@]}" KBUILD_VMLINUX_OBJS="wake.a ${extra:+$extra }arch/arm64/lib/lib.a lib/lib.a" Image.gz
cmp "$w/kernel/.config" .config
python3 -B "$j/check_config.py" .config
grep ' gserial_suspend$' System.map
grep -aq "fajita-lab ACM unarmed wake deferred" arch/arm64/boot/Image
sha256sum .config arch/arm64/boot/Image{,.gz} >SHA256SUMS
if [[ ${1:-} == --virt ]]; then
    bash "$j/virt-inputs.sh" wake >virt.inputs
    sha256sum virt.inputs >>SHA256SUMS
fi
