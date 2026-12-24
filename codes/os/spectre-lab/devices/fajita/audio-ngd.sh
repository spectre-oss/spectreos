#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Isolated SLIMbus init ordering experiment. Preserve the baseline object.
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
base=$w/audio-kernel
k=$w/audio-ngd
m=$w/ngd-objects
exec 9>"$base.lock"
flock -n 9
(cd "$base"; sha256sum --quiet -c SHA256SUMS)
[[ $(cat "$w/mainline.rev") == a867c0a1f40f635433ebfba772234fd41462c753 ]]
if [[ ! -d $k ]]; then cp -a "$base" "$k"; fi
. "$j/driver-sources.sh"
prepare_ngd "$m"
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
"${build[@]}" M="$m" qcom-ngd-ctrl.o
cd "$k"
orig=drivers/slimbus/qcom-ngd-ctrl.o
if [[ ! -f ngd.a || built-in.a -nt ngd.a || $m/qcom-ngd-ctrl.o -nt ngd.a ]]; then
    mapfile -t all < <(llvm-ar t built-in.a)
    [[ $(printf '%s\n' "${all[@]}" | grep -Fxc "$orig") == 1 ]]
    # Thin archive paths must be relative to the build root.
    llvm-ar cDPrST ngd.next.a "${all[@]/#"$orig"/"$m/qcom-ngd-ctrl.o"}"
    mv ngd.next.a ngd.a
fi
"${build[@]}" KBUILD_VMLINUX_OBJS="ngd.a arch/arm64/lib/lib.a lib/lib.a" Image.gz
cmp .config "$base/.config"
python3 -B "$j/check_config.py" .config
grep -aq 'ngd-lab QMI lookup registration' arch/arm64/boot/Image
grep -E ' t (qcom_slim_ngd_init|deferred_probe_initcall|loopback_probe)$' System.map
sha256sum .config arch/arm64/boot/Image{,.gz} >SHA256SUMS
