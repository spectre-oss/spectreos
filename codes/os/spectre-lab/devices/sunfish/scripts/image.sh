#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../../.."
D=$PWD/dist/os/evidence/sunfish-20261212
C=$D/continuation
W=$PWD/dist/os/spectre-lab
export PATH="$D/usr/bin:$PATH"
mode=${1:-minimal}
kernel=$W/kernel
extra=()
if [[ "$mode" == serial-candidate ]]; then
 # Use a separate kernel build and the verified serial userspace.
 kernel=$(realpath -e "${2:?provide a Lab kernel output directory}")
 baseline=$W/ssh/serial
 sha256sum -c "$baseline/SHA256SUMS"
 cmp "$kernel/.config" "$W/ssh/minimal/staged/config"
 cmp "$kernel/arch/arm64/boot/dts/qcom/sm7150-google-sunfish.dtb" \
     "$W/ssh/minimal/staged/sm7150-google-sunfish.dtb"
 W=$(mktemp -d "$W/candidate.XXXXXXXX")
 mkdir "$W/serial"
 cp "$baseline/lab.cpio.gz" "$W/serial/"
 cmp "$baseline/lab.cpio.gz" "$W/serial/lab.cpio.gz"
 extra=(--direct-lab)
elif [[ "$mode" == direct || "$mode" == touch || "$mode" == serial ]]; then
 W=$W/ssh
 extra=(--direct-lab)
elif [[ "$mode" == ssh ]]; then
 W=$W/ssh
 mode=minimal
fi
case "$mode" in
 serial-candidate) B=$W/serial ;;
 minimal|direct|touch|serial|baseline) B=$W/$mode ;;
 *) exit 2 ;;
esac
mkdir -p "$B"
exec 9>"$B/.image.lock"
flock -n 9 || { echo "Lab packaging already running" >&2; exit 1; }
pending=$(mktemp -d "$B/.pending.XXXXXXXX")
trap 'rm -rf "$pending"' EXIT
case "$mode" in
 direct|touch|serial)
 sha256sum -c "$W/minimal/SHA256SUMS"
 K=$W/minimal/staged
 (cd "$K"; sha256sum -c SHA256SUMS)
 ;;
 baseline) K=$C/integrated103-build/kernel-pixel-4a/out ;;
 minimal|serial-candidate)
 K=$B/staged
 mkdir -p "$K"
 cp "$kernel/.config" "$K/config"
 cp "$kernel/arch/arm64/boot/vmlinuz.efi" "$K/vmlinuz"
 cp "$kernel/arch/arm64/boot/dts/qcom/sm7150-google-sunfish.dtb" "$K/"
 (cd "$K"; sha256sum config vmlinuz sm7150-google-sunfish.dtb >SHA256SUMS)
 ;;
esac
initrd=$W/lab.cpio.gz
if [[ "$mode" == touch || "$mode" == serial || "$mode" == serial-candidate ]]; then initrd=$B/lab.cpio.gz; fi
"$D/venv/bin/python" codes/os/spectre-nix/devices/pixel-4a/firmware/build-uboot-embedded-control.py \
 --uboot-tree codes/u-boot --build-dir "$B/uboot" --dtc "$D/obj/scripts/dtc/dtc" \
 --abl-dtb "$C/prior-uboot/dtb" --output "$pending/boot.img" --no-storage --display-markers \
 "${extra[@]}" --return-bootloader --ramdisk-kernel --display-kernel-out "$K" \
 --display-busybox "${BUSYBOX:-$C/module107/busybox-1.37.0/busybox}" \
 --lab-initrd "$initrd" --lab-sha256 "$(sha256sum "$initrd" | cut -d' ' -f1)" --jobs 4
cmp "$initrd" "$B/uboot/sunfish-initrd.gz"
cmp "$K/vmlinuz" "$B/uboot/sunfish-vmlinuz"
"$D/venv/bin/python" codes/os/spectre-lab/scripts/verify.py "$B" "$K" "$C/prior-uboot/dtb" "$pending/boot.img" "${extra[@]}"
digest=$(sha256sum "$pending/boot.img")
{
 printf '%s  %s\n' "${digest%% *}" "$B/boot.img"
 sha256sum "$initrd" "$B/uboot/sunfish-linux.dtb" "$K/vmlinuz"
} >"$pending/SHA256SUMS"
mv "$pending/boot.img" "$B/boot.img"
mv "$pending/SHA256SUMS" "$B/SHA256SUMS"
cat "$B/SHA256SUMS"
