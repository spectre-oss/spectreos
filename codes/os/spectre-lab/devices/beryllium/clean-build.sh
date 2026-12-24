#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Remove reproducible intermediate build artifacts under dist/os/spectre-lab/beryllium/
# while keeping all verified boot images, screen-off park image, private captures/serial,
# tools, and SHA256SUMS intact.
set -euo pipefail
cd "$(dirname "$0")"
out=$(realpath ../../../../../dist/os/spectre-lab/beryllium)

if [[ ! -d "$out" ]]; then
    echo "Nothing to clean: $out does not exist"
    exit 0
fi

# 1. Remove reproducible source trees, intermediate build dirs, and staging files
rm -rf \
    "$out/mainline" \
    "$out/mainline.rev" \
    "$out/mainline.sig" \
    "$out/prod-kernel" \
    "$out/u-boot-src" \
    "$out/u-boot-build" \
    "$out/u-boot.rev" \
    "$out/fit-work" \
    "$out/recheck" \
    "$out/ui-cargo" \
    "$out/beryllium.dtb.dts" \
    "$out/ui-slpi.dtb.dts" \
    "$out/fw-trial/unpack" \
    "$out/fw-trial/work" \
    "$out/fw-trial/initrd" \
    "$out/fw-trial/fw-lab.cpio.gz" \
    "$out/fw-trial/fw-lab.dts" \
    "$out/fw-trial/fw-lab.dtb"

# 2. Prune kernel/ down to the 5 files referenced by SHA256SUMS & screen-image.sh
if [[ -d "$out/kernel" ]]; then
    find "$out/kernel" -mindepth 1 \( -type f -o -type l \) \
        ! -path "$out/kernel/.config" \
        ! -path "$out/kernel/System.map" \
        ! -path "$out/kernel/vmlinux" \
        ! -path "$out/kernel/arch/arm64/boot/Image.gz" \
        ! -path "$out/kernel/scripts/dtc/dtc" \
        -delete
    find "$out/kernel" -mindepth 1 -type d -empty -delete
fi

# 3. Verify preserved artifacts still match SHA256SUMS
if [[ -f "$out/SHA256SUMS" ]]; then
    (cd "$out" && sha256sum --quiet -c SHA256SUMS)
fi
if [[ -f "$out/screen/SHA256SUMS" ]]; then
    (cd "$out/screen" && sha256sum --quiet -c SHA256SUMS)
fi

echo "PASS clean-build complete (remaining size: $(du -sh "$out" | awk '{print $1}'))"
