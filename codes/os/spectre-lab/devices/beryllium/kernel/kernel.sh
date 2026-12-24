#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath ../../../../../..)
out="$root/dist/os/spectre-lab/beryllium"
src="$out/mainline"
rev=$(git -C "$root/codes/kernel" rev-parse 0e88e0c95)

mkdir -p "$out/kernel" "$out/tools"
install -m 755 "$PWD/bc-shim.py" "$out/tools/bc"
export PATH="/usr/lib/llvm22/bin:$out/tools:$PATH"

exec 9>"$out/kernel.lock"
flock -n 9 || exit 1

patch_sig=$( (echo "$rev"; sha256sum patches/*.patch 2>/dev/null || true) | sha256sum | awk '{print $1}' )
if [[ ! -e "$src" || "$(cat "$out/mainline.sig" 2>/dev/null || true)" != "$patch_sig" ]]; then
    rm -rf "$src"
    tmp=$(mktemp -d "$out/source.XXXXXXXX")
    git -C "$root/codes/kernel" archive "$rev" | tar -xf - -C "$tmp"
    for p in patches/*.patch; do
        [[ -f "$p" ]] || continue
        patch -d "$tmp" -p1 -s < "$p"
    done
    mv -T "$tmp" "$src"
    echo "$rev" > "$out/mainline.rev"
    echo "$patch_sig" > "$out/mainline.sig"
fi
[[ $(cat "$out/mainline.rev") == "$rev" ]]

build=(make -s -C "$src" O="$out/kernel" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- -j"${JOBS:-8}")
"${build[@]}" KCONFIG_ALLCONFIG="$PWD/lab_defconfig" alldefconfig
make -s -C "$src" O="$out/recheck" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- KCONFIG_ALLCONFIG="$PWD/lab_defconfig" alldefconfig
cmp "$out/kernel/.config" "$out/recheck/.config"
python3 check_config.py "$out/kernel/.config"
"${build[@]}" Image.gz scripts/dtc/dtc

# Compile Lab DTB using the freshly built dtc from the kernel tree
dtc="$out/kernel/scripts/dtc/dtc"
cc -E -P -nostdinc -undef -D__DTS__ -x assembler-with-cpp \
  -I"$src/arch/arm64/boot/dts/qcom" -I"$src/scripts/dtc/include-prefixes" \
  "$PWD/lab.dts" -o "$out/beryllium.dtb.dts"
"$dtc" -I dts -O dtb -o "$out/beryllium.dtb.tmp" "$out/beryllium.dtb.dts"
python3 check_dtb.py "$dtc" "$out/beryllium.dtb.tmp"
mv "$out/beryllium.dtb.tmp" "$out/beryllium.dtb"

# Compile UI SLPI Lab DTB (keeps storage/modem/IPA/ADSP/CDSP/Venus disabled)
cc -E -P -nostdinc -undef -D__DTS__ -x assembler-with-cpp \
  -I"$src/arch/arm64/boot/dts/qcom" -I"$src/scripts/dtc/include-prefixes" \
  "$PWD/ui-slpi.dts" -o "$out/ui-slpi.dtb.dts"
"$dtc" -I dts -O dtb -o "$out/ui-slpi.dtb.tmp" "$out/ui-slpi.dtb.dts"
python3 check_dtb.py --allow-slpi "$dtc" "$out/ui-slpi.dtb.tmp"
mv "$out/ui-slpi.dtb.tmp" "$out/ui-slpi.dtb"
