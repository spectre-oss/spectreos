#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Isolated WCN3990 ROM shutdown profile.
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
base=$w/wcn-kernel
k=$w/wcn-rom
m=$w/rom-objects
extras=()
if [[ ${BOARD_SAMPLE:-0} == 1 ]]; then
    k=$w/wcn-board
    extras=(fajita-board.o)
fi
exec 9>"$base.lock"
flock -n 9
(cd "$base"; sha256sum --quiet -c SHA256SUMS)
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
if [[ ! -d $k ]]; then cp -a "$base" "$k"; fi
. "$j/driver-sources.sh"
prepare_wcn "$m" "${#extras[@]}"
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
"${build[@]}" M="$m" hci_qca.o "${extras[@]}"
cd "$k"
orig=drivers/bluetooth/hci_qca.o
if [[ ! -f rom.a || built-in.a -nt rom.a || $m/hci_qca.o -nt rom.a ]]; then
    mapfile -t all < <(llvm-ar t built-in.a)
    [[ $(printf '%s\n' "${all[@]}" | grep -Fxc "$orig") == 1 ]]
    # Thin archive paths must be relative to the build root.
    llvm-ar cDPrST rom.next.a "${all[@]/#"$orig"/"$m/hci_qca.o"}"
    mv rom.next.a rom.a
fi
"${build[@]}" KBUILD_VMLINUX_OBJS="rom.a ${extras[*]/#/$m/} arch/arm64/lib/lib.a lib/lib.a" Image.gz
cmp .config "$base/.config"
python3 -B "$j/check_config.py" .config
grep -aq 'WCN3990 ROM shutdown' arch/arm64/boot/Image
if (( ${#extras[@]} )); then
    grep -aq 'lab-board size=' arch/arm64/boot/Image
fi
sha256sum .config arch/arm64/boot/Image{,.gz} >SHA256SUMS
