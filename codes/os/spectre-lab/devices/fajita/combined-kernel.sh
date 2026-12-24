#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
base=$w/combined-base
k=$w/combined
exec 9>"$base.lock"
flock -n 9
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
(cd "$base"; sha256sum --quiet -c SHA256SUMS)
if [[ ! -d $k ]]; then cp -a "$base" "$k"; fi
cmp "$base/.config" "$k/.config"
. "$j/driver-sources.sh"
bt=$w/combined-bt
ngd=$w/combined-ngd
prepare_wcn "$bt" 1
prepare_ngd "$ngd"
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
"${build[@]}" M="$bt" hci_qca.o fajita-board.o
"${build[@]}" M="$ngd" qcom-ngd-ctrl.o
cd "$k"
if [[ ! -f combined.a || built-in.a -nt combined.a || $bt/hci_qca.o -nt combined.a ||
      $ngd/qcom-ngd-ctrl.o -nt combined.a ]]; then
    mapfile -t all < <(llvm-ar t built-in.a)
    for obj in drivers/bluetooth/hci_qca.o drivers/slimbus/qcom-ngd-ctrl.o; do
        [[ $(printf '%s\n' "${all[@]}" | grep -Fxc "$obj") == 1 ]]
    done
    all=("${all[@]/#drivers\/bluetooth\/hci_qca.o/$bt\/hci_qca.o}")
    all=("${all[@]/#drivers\/slimbus\/qcom-ngd-ctrl.o/$ngd\/qcom-ngd-ctrl.o}")
    llvm-ar cDPrST combined.next.a "${all[@]}"
    mv combined.next.a combined.a
fi
"${build[@]}" KBUILD_VMLINUX_OBJS="combined.a $bt/fajita-board.o arch/arm64/lib/lib.a lib/lib.a" Image.gz
cmp "$base/.config" .config
python3 -B "$j/check_config.py" .config
sha256sum .config arch/arm64/boot/Image{,.gz} >SHA256SUMS
