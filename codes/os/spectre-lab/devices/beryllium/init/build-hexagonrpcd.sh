#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Cross-compile static AArch64 hexagonrpcd from linux-msm/hexagonrpc.
set -euo pipefail
cd "$(dirname "$0")"
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
mkdir -p "$out/tools"
dest="$out/tools/hexagonrpcd"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Clone upstream hexagonrpc default branch (main) matching the file list below
git clone --depth 1 https://github.com/linux-msm/hexagonrpc.git "$tmp/src" >/dev/null 2>&1
rev=$(git -C "$tmp/src" rev-parse HEAD)

src="$tmp/src"
aarch64-linux-gnu-gcc -Os -static -s -D_GNU_SOURCE \
    -Wall -Wno-unused-parameter -Wno-sign-compare \
    -I"$src/include" -I"$src/libhexagonrpc" -I"$src/hexagonrpcd" \
    "$src/libhexagonrpc/error.c" \
    "$src/libhexagonrpc/handle.c" \
    "$src/libhexagonrpc/hexagonrpc.c" \
    "$src/libhexagonrpc/session.c" \
    "$src/libhexagonrpc/interface/remotectl.c" \
    "$src/hexagonrpcd/apps_mem.c" \
    "$src/hexagonrpcd/apps_std.c" \
    "$src/hexagonrpcd/interface/adsp_default_listener.c" \
    "$src/hexagonrpcd/interface/adsp_listener.c" \
    "$src/hexagonrpcd/interface/apps_mem.c" \
    "$src/hexagonrpcd/interface/apps_std.c" \
    "$src/hexagonrpcd/hexagonfs.c" \
    "$src/hexagonrpcd/hexagonfs_mapped.c" \
    "$src/hexagonrpcd/hexagonfs_plat_subtype_name.c" \
    "$src/hexagonrpcd/hexagonfs_virt_dir.c" \
    "$src/hexagonrpcd/iobuffer.c" \
    "$src/hexagonrpcd/listener.c" \
    "$src/hexagonrpcd/localctl.c" \
    "$src/hexagonrpcd/rpcd.c" \
    "$src/hexagonrpcd/rpcd_builder.c" \
    -lpthread -o "$tmp/hexagonrpcd"

LC_ALL=C readelf -h "$tmp/hexagonrpcd" | grep -q 'Machine:.*AArch64'
if readelf -l "$tmp/hexagonrpcd" | grep -q INTERP; then
    echo "ERROR: hexagonrpcd is not statically linked" >&2
    exit 1
fi

mv "$tmp/hexagonrpcd" "$dest"
echo "$rev" > "$out/tools/hexagonrpcd.rev"
echo "PASS hexagonrpcd static AArch64 built (rev=$rev, size=$(stat -c%s "$dest") bytes)"
