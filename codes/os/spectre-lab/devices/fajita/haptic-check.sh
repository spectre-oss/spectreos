#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
(cd "$w"; sha256sum --quiet -c SHA256SUMS)
k=$w/haptic-check
m=$w/haptic-objects
src=$w/inventory/sdm845
exec 9>"$k.lock"
flock -n 9
(cd "$src"; grep -F 'spmi-haptics' "$OLDPWD/drivers.sha256" | sha256sum --quiet -c -)
(cd "$k"; sha256sum --quiet -c SHA256SUMS)
sed 's/^# CONFIG_INPUT_FF_MEMLESS is not set$/CONFIG_INPUT_FF_MEMLESS=y/' "$w/platform-kernel/.config" | cmp - "$k/.config"
mkdir -p "$m/dt-bindings/input"
cp -u "$src/dt-bindings/input/qcom,spmi-haptics.h" "$m/dt-bindings/input/"
cmp "$src/dt-bindings/input/qcom,spmi-haptics.h" "$m/dt-bindings/input/qcom,spmi-haptics.h"
patch -s --fuzz=0 -o "$m/new.c" "$src/qcom-spmi-haptics.c" < haptic-lab.patch
cmp -s "$m/new.c" "$m/qcom-spmi-haptics.c" || cp "$m/new.c" "$m/qcom-spmi-haptics.c"
printf 'ccflags-y += -I$(src)\nobj-y += qcom-spmi-haptics.o\n' > "$m/Makefile"
make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 M="$m" qcom-spmi-haptics.o
llvm-nm "$m/qcom-spmi-haptics.o" | grep ' t spmi_haptics_probe$'
python3 -B haptic-fixture.py "$w" > "$m/test.inc"
aarch64-linux-gnu-gcc -I"$m" -Os -Wall -Wextra -Werror -Wno-unused-parameter -static test-haptic.c -o "$m/test-haptic"
"$tools/continuation/usr/bin/qemu-aarch64-static" "$m/test-haptic"
if [[ ${1:-} == --link ]]; then
    out=$w/haptic-linked
    if [[ ! -d $out ]]; then cp -a "$k" "$out"; fi
    cmp "$k/.config" "$out/.config"
    make -s -C "$w/mainline" O="$out" ARCH=arm64 LLVM=1 -j8 \
        KBUILD_VMLINUX_OBJS="built-in.a $m/qcom-spmi-haptics.o arch/arm64/lib/lib.a lib/lib.a" Image.gz
    cmp "$k/.config" "$out/.config"
    grep -E ' t spmi_haptics_probe$' "$out/System.map"
    python3 -B check_config.py "$out/.config"
    "$tools/venv/bin/python" -B - "$w/fajita.dtb" <<'PY'
from platform_inventory import libfdt, walk
from pathlib import Path
import sys
for path, on, props in walk(libfdt.Fdt(Path(sys.argv[1]).read_bytes())):
    if on and b'haptic' in props.get('compatible', b''):
        raise ValueError(path)
print('PASS no active haptic endpoint in Lab DT')
PY
    (cd "$out"; sha256sum .config arch/arm64/boot/Image{,.gz} >SHA256SUMS)
fi
