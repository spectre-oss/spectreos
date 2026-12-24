#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
k=$w/slider-kernel
m=$w/slider-keys
case ${1:-} in
    --virt) k=$w/slider-virt; m=$w/slider-virt-keys ;;
    "") ;;
    *) exit 2 ;;
esac
src=$w/mainline/drivers/input/keyboard
exec 9>"$k.lock"
flock -n 9
(cd "$w"; sha256sum --quiet -c SHA256SUMS)
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
if [[ ! -d $k ]]; then cp -a "$w/kernel" "$k"; fi
cmp "$w/kernel/.config" "$k/.config"
mkdir -p "$m"
cc -Wall -Wextra -Werror -Wno-unused-parameter -fsanitize=undefined -fno-sanitize-recover=all test_contacts.c -o "$m/test_contacts"
"$m/test_contacts"
cmp -s "$src/Makefile" "$m/Makefile" || cp "$src/Makefile" "$m/"
sed -e '/^static DEVICE_ATTR(disabled_switches/,/gpio_keys_store_disabled_switches);/{ /gpio_keys_store_disabled_switches);/r slider-contacts.inc
}' -e '/^static struct attribute \*gpio_keys_attrs\[\] = {/a\	\&dev_attr_lab_contacts.attr,' "$src/gpio_keys.c" >"$m/new.c"
grep -q 'static DEVICE_ATTR_RO(lab_contacts)' "$m/new.c"
cmp -s "$m/new.c" "$m/gpio_keys.c" || cp "$m/new.c" "$m/gpio_keys.c"
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
"${build[@]}" M="$m" gpio_keys.o
extra=
if [[ ${1:-} == --virt ]]; then
    for f in kernel/irq/irq_sim.c drivers/gpio/gpio-sim.c drivers/usb/{class/cdc-acm.c,class/cdc-acm.h,gadget/udc/dummy_hcd.c}; do
        cmp -s "$w/mainline/$f" "$m/${f##*/}" || cp "$w/mainline/$f" "$m/"
    done
    "${build[@]}" M="$m" irq_sim.o gpio-sim.o dummy_hcd.o cdc-acm.o
    extra="$m/irq_sim.o $m/gpio-sim.o $m/dummy_hcd.o $m/cdc-acm.o"
fi
cd "$k"
if [[ ! -f slider.a || built-in.a -nt slider.a || $m/gpio_keys.o -nt slider.a ]]; then
    mapfile -t all < <(llvm-ar t built-in.a)
    [[ $(printf '%s\n' "${all[@]}" | grep -Fxc drivers/input/keyboard/gpio_keys.o) == 1 ]]
    all=("${all[@]/#drivers\/input\/keyboard\/gpio_keys.o/$m\/gpio_keys.o}")
    llvm-ar cDPrST slider.next.a "${all[@]}"
    mv slider.next.a slider.a
fi
"${build[@]}" KBUILD_VMLINUX_OBJS="slider.a ${extra:+$extra }arch/arm64/lib/lib.a lib/lib.a" Image.gz
cmp "$w/kernel/.config" .config
python3 -B "$j/check_config.py" .config
grep ' lab_contacts_show$' System.map
sha256sum .config arch/arm64/boot/Image{,.gz} >SHA256SUMS
if [[ ${1:-} == --virt ]]; then
    bash "$j/virt-inputs.sh" slider >virt.inputs
    sha256sum virt.inputs "$w/mainline"/drivers/usb/{class/cdc-acm.[ch],gadget/udc/dummy_hcd.c,gadget/function/u_serial.[ch]} >>SHA256SUMS
fi
