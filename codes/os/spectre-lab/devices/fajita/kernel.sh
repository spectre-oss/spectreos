#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath ../../../../..)
out="$root/dist/os/spectre-lab/fajita"
src="$out/mainline"
rev=a867c0a1f40f635433ebfba772234fd41462c753
tools="$root/dist/os/evidence/sunfish-20261212"
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
mkdir -p "$out/kernel"
exec 9>"$out/kernel.lock"
flock -n 9 || exit 1
if [[ ! -e "$src" ]]; then
    tmp=$(mktemp -d "$out/source.XXXXXXXX")
    git -C "$root/codes/kernel" archive "$rev" | tar -xf - -C "$tmp"
    mv -T "$tmp" "$src"
    echo "$rev" > "$out/mainline.rev"
fi
[[ $(cat "$out/mainline.rev") == "$rev" ]]
build=(make -s -C "$src" O="$out/kernel" ARCH=arm64 LLVM=1 -j"${JOBS:-8}")
"${build[@]}" KCONFIG_ALLCONFIG="$PWD/lab_defconfig" alldefconfig
make -s -C "$src" O="$out/recheck" ARCH=arm64 LLVM=1 KCONFIG_ALLCONFIG="$PWD/lab_defconfig" alldefconfig
cmp "$out/kernel/.config" "$out/recheck/.config"
python3 check_config.py "$out/kernel/.config"
"${build[@]}" Image.gz
make KERNEL="$src" DTC="$out/kernel/scripts/dtc/dtc" DTB="$out/fajita.dtb" check
