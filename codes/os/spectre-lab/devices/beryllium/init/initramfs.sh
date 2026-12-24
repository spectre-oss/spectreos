#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
mkdir -p "$out"
tmp=$(mktemp -d "$out/pack.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp"/{bin,dev,sys,proc,tmp,run}
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    lab-init.c ../../../common/init/drm.c -o "$tmp/init"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    cam-probe.c -o "$tmp/bin/cam-probe"

readelf -h "$tmp/init" "$tmp/bin/cam-probe" | grep 'Machine:.*AArch64'
if readelf -l "$tmp/init" "$tmp/bin/cam-probe" | grep INTERP; then
    echo "ERROR: dynamically linked binary in initramfs" >&2
    exit 1
fi

cd "$tmp"
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 > "$out/lab.cpio.gz.tmp"
mv "$out/lab.cpio.gz.tmp" "$out/lab.cpio.gz"
ls -lh "$out/lab.cpio.gz"
