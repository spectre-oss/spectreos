#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
k=$w/cphy-kernel
sub=drivers/media/platform/qcom/camss
m=$w/media-objects
exec 9>"$w/media-kernel.lock"
flock -n 9
(cd "$w/media-kernel"; sha256sum --quiet -c SHA256SUMS)
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
if [[ ! -d $k ]]; then cp -a "$w/media-kernel" "$k"; fi
key=$(sha256sum camss-845-cphy.patch | cut -d' ' -f1)
d=$w/receiver.$key
if [[ ! -e $d/.ready ]]; then
    tmp=$(mktemp -d "$w/receiver-build.XXXXXXXX")
    cp -a "$w/mainline/$sub/." "$tmp/"
    patch -d "$tmp" -s --batch --fuzz=0 -p1 < camss-845-cphy.patch
    touch "$tmp/.ready"
    mv "$tmp" "$d"
fi
export KBUILD_KCONFIG=$k/Kconfig.lab
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
cd "$k"
mapfile -t all < <(llvm-ar t built-in.a)
objects=()
for i in "${!all[@]}"; do
    if [[ ${all[i]} == "$sub/"*.o ]]; then
        obj=${all[i]##*/}
        objects+=("$obj")
        all[i]=$d/$obj
    fi
done
[[ ${#objects[@]} == 27 ]]
"${build[@]}" M="$d" "${objects[@]}"
if [[ ! -e receiver.a || $(cat receiver.key 2>/dev/null) != "$key" || built-in.a -nt receiver.a ]]; then
    llvm-ar cDPrST receiver.new.a "${all[@]}"
    mv receiver.new.a receiver.a
    echo "$key" >receiver.key
fi
objects=(qcom-spmi-haptics.o imx371.o imx376.o imx519.o lc898217xc.o titan-observe.o)
"${build[@]}" KBUILD_VMLINUX_OBJS="receiver.a arch/arm64/lib/lib.a lib/lib.a ${objects[*]/#/$m/}" Image.gz
cmp .config "$w/media-kernel/.config"
python3 -B "$j/check_config.py" .config
grep -E ' [trT] (lane_regs_sdm845_3ph|imx519_probe|camss_probe)$' System.map
sha256sum .config System.map arch/arm64/boot/Image{,.gz} >SHA256SUMS
