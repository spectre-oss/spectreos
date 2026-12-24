#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
export PATH="$tools/usr/lib/llvm22/bin:/usr/lib/llvm22/bin:$tools/usr/bin:$PATH"
k=$w/media-kernel
m=$w/media-objects
src=$w/inventory/sdm845
exec 9>"$k.lock"
flock -n 9
(cd "$src"; sha256sum -c "$j/drivers.sha256")
(cd "$w/platform-kernel"; sha256sum --quiet -c SHA256SUMS)
mkdir -p "$k" "$m"
if [[ ! -e $k/vmlinux ]]; then
    cp -a "$w/platform-kernel/." "$k/"
fi
mkdir -p "$m/dt-bindings/input"
copy_changed() {
    cmp -s "$1" "$2" || cp "$1" "$2"
}
copy_changed "$src/dt-bindings/input/qcom,spmi-haptics.h" "$m/dt-bindings/input/qcom,spmi-haptics.h"
for name in qcom-spmi-haptics lc898217xc; do
    copy_changed "$src/$name.c" "$m/$name.c"
done
for sensor in imx371 imx376 imx519; do
    sed -E '/^static int imx[0-9]+_(set_pad_format|get_selection)\(struct v4l2_subdev \*sd,$/a\\t\t\t\tconst struct v4l2_subdev_client_info *ci,' "$src/$sensor.c" > "$m/$sensor.c.new"
    if [[ $sensor == imx371 ]]; then patch --batch --fuzz=0 "$m/$sensor.c.new" < "$j/front-id.patch"; fi
    if [[ $sensor == imx376 ]]; then patch --batch --fuzz=0 --no-backup-if-mismatch "$m/$sensor.c.new" < "$j/aux-id.patch"; fi
    if [[ $sensor == imx519 ]]; then patch --batch --fuzz=0 "$m/$sensor.c.new" < "$j/main-id.patch"; fi
    if [[ $sensor != imx519 ]]; then patch --batch --fuzz=0 "$m/$sensor.c.new" < "$j/bars-${sensor#imx}.patch"; fi
    copy_changed "$m/$sensor.c.new" "$m/$sensor.c"
    [[ $(grep -Fc 'const struct v4l2_subdev_client_info *ci,' "$m/$sensor.c") == 2 ]]
done
export KBUILD_KCONFIG=$k/Kconfig.lab
cat "$w/mainline/Kconfig" > "$KBUILD_KCONFIG.new"
cat >> "$KBUILD_KCONFIG.new" <<'KCONFIG'

config FAJITA_SENSOR_CHECK
    def_bool y
    depends on VIDEO_DEV && I2C
    select V4L2_CCI_I2C
    select V4L2_FWNODE
KCONFIG
copy_changed "$KBUILD_KCONFIG.new" "$KBUILD_KCONFIG"
build=(make -s -C "$w/mainline" O="$k" ARCH=arm64 LLVM=1 -j8)
# Kbuild still checks source dependencies in Image.gz. Only reuse the
# prepared configuration when its inputs and generated outputs match.
key=$( { sha256sum "$j/driver-check.sh" "$w/platform-kernel/.config" "$KBUILD_KCONFIG" "$w/mainline.rev"; clang --version; } | sha256sum | cut -d' ' -f1)
stamp=$k/prepared.$key
if [[ -f $stamp ]] && (cd "$k"; sha256sum --quiet -c "$stamp"); then
    echo "Reusing checked media configuration"
else
    cp "$w/platform-kernel/.config" "$k/.config"
    "$w/mainline/scripts/config" --file "$k/.config" -e MEDIA_SUPPORT -e MEDIA_SUPPORT_FILTER -e MEDIA_CAMERA_SUPPORT -e MEDIA_PLATFORM_SUPPORT -e VIDEO_DEV -e MEDIA_CONTROLLER -e VIDEO_V4L2_SUBDEV_API -e V4L2_FWNODE -e V4L_PLATFORM_DRIVERS -e INPUT_FF_MEMLESS -e VIDEO_QCOM_CAMSS -e SDM_CAMCC_845 -e PHY_QCOM_MIPI_CSI2 -e I2C_QCOM_CCI
    "${build[@]}" olddefconfig
    python3 -B check_config.py "$k/.config"
    "${build[@]}" prepare
    (cd "$k"; sha256sum .config include/config/auto.conf include/generated/autoconf.h > "$stamp")
fi
python3 -B check_config.py "$k/.config"
objects=(qcom-spmi-haptics.o imx371.o imx376.o imx519.o lc898217xc.o)
copy_changed "$j/titan-observe.c" "$m/titan-observe.c"
objects+=(titan-observe.o)
printf 'ccflags-y += -I$(src)\nobj-y += %s\n' "${objects[*]}" > "$m/Makefile.new"
copy_changed "$m/Makefile.new" "$m/Makefile"
"${build[@]}" M="$m" -k "${objects[@]}"
(cd "$m"; file "${objects[@]}")
for symbol in VIDEO_QCOM_CAMSS SDM_CAMCC_845 PHY_QCOM_MIPI_CSI2 GENERIC_PHY_MIPI_DPHY I2C_QCOM_CCI V4L2_CCI_I2C INPUT_FF_MEMLESS; do
    grep -Fx "CONFIG_$symbol=y" "$k/.config"
done
# This pinned arm64 configuration links two additional built-in archives.
# Avoid touching the common kernel source or the verified RAM profiles.
archives="built-in.a arch/arm64/lib/lib.a lib/lib.a"
grep -Eq 'built-in.a +arch/arm64/lib/lib.a +lib/lib.a;' "$w/platform-kernel/.built-in-fixup.a.cmd"
"${build[@]}" KBUILD_VMLINUX_OBJS="$archives ${objects[*]/#/$m/}" Image.gz
for name in imx371 imx376 imx519 lc898217xc spmi_haptics; do
    grep -E " [tT] ${name}_probe$" "$k/System.map"
done
(cd "$k"; sha256sum .config System.map arch/arm64/boot/Image{,.gz} > SHA256SUMS)
