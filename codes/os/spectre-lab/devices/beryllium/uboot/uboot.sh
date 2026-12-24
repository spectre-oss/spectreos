#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Build Poco F1 (beryllium) U-Boot offline for RAM-only Lab handoff.
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath ../../../../../..)
out="$root/dist/os/spectre-lab/beryllium"
usrc="$out/u-boot-src"
ubld="$out/u-boot-build"
dtc_dir="$out/kernel/scripts/dtc"
export PATH="$dtc_dir:$PATH"

mkdir -p "$ubld"
if [[ ! -e "$usrc" ]]; then
    tmp=$(mktemp -d "$out/uboot-src.XXXXXXXX")
    git -C "$root/context/u-boot" archive HEAD | tar -xf - -C "$tmp"
    mv -T "$tmp" "$usrc"
    git -C "$root/context/u-boot" rev-parse HEAD > "$out/u-boot.rev"
fi

# Lab environment: automatically verify and boot the bundled Linux FIT passed as Android ramdisk
cat > "$usrc/board/qualcomm/beryllium_lab.env" <<'EOF'
bootdelay=0
stdin=serial
stdout=serial,vidconsole
stderr=serial,vidconsole
bootcmd=echo SPECTRE BERYLLIUM U-BOOT LAB HANDOFF; if test -n ${prevbl_initrd_start_addr}; then iminfo ${prevbl_initrd_start_addr} && bootm ${prevbl_initrd_start_addr}; else echo ERROR: missing prevbl_initrd_start_addr; reset; fi
EOF

cat > "$ubld/lab.fragment" <<'EOF'
CONFIG_DEFAULT_DEVICE_TREE="qcom/sdm845-xiaomi-beryllium-tianma"
# CONFIG_OF_UPSTREAM_BUILD_VENDOR is not set
CONFIG_ENV_DEFAULT_ENV_TEXT_FILE="board/qualcomm/beryllium_lab.env"
CONFIG_BOOTDELAY=0
CONFIG_ENV_IS_NOWHERE=y
CONFIG_CMD_BOOTM=y
CONFIG_CMD_IMI=y
CONFIG_FIT=y
CONFIG_SHA256=y
CONFIG_GZIP=y
CONFIG_CMD_BOOTI=y
CONFIG_SYS_BOOTM_LEN=0x8000000
CONFIG_SAVE_PREV_BL_INITRAMFS_START_ADDR=y
CONFIG_SAVE_PREV_BL_FDT_ADDR=y
# CONFIG_REQUIRE_SERIAL_CONSOLE is not set
# CONFIG_BUTTON_CMD is not set
# CONFIG_USB_FUNCTION_FASTBOOT is not set
# CONFIG_FASTBOOT is not set
# CONFIG_FASTBOOT_FLASH is not set
# CONFIG_CMD_USB_MASS_STORAGE is not set
# CONFIG_CMD_DFU is not set
# CONFIG_TOOLS_MKEFICAPSULE is not set
# CONFIG_TOOLS_LIBCRYPTO is not set
EOF

make -s -C "$usrc" O="$ubld" CROSS_COMPILE=aarch64-linux-gnu- qcom_defconfig
"$usrc/scripts/kconfig/merge_config.sh" -m -O "$ubld" "$ubld/.config" "$ubld/lab.fragment"
make -s -C "$usrc" O="$ubld" CROSS_COMPILE=aarch64-linux-gnu- olddefconfig
rm -rf "$ubld/tools/generated"
make -s -C "$usrc" O="$ubld" CROSS_COMPILE=aarch64-linux-gnu- KCFLAGS="" HOSTCFLAGS="-DOPENSSL_ENGINE_STUBS" -j"${JOBS:-8}" all

ls -lh "$ubld/u-boot-nodtb.bin" "$ubld/dts/dt.dtb" "$ubld/tools/mkimage"
echo "PASS Beryllium U-Boot offline build"
