#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")"
out=$(realpath ../../../../../dist/os/spectre-lab/fajita)
tools="$out/tools"
if [[ ! -x "$tools/busybox-1.37.0/busybox" ]]; then
    mkdir -p "$tools"
    cp "${BUSYBOX_ARCHIVE:-../../../../../dist/os/evidence/sunfish-20261212/continuation/module107/busybox-1.37.0.tar.bz2}" "$tools/"
    bash busybox.sh "$tools"
fi
tmp=$(mktemp -d "$out/pack.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp"/{bin,dev,sys,proc,tmp,run}
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s ../../common/init/{init,drm}.c -o "$tmp/init"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s log-snapshot.c -o "$tmp/bin/log-snapshot"
install -m 755 "$tools/busybox-1.37.0/busybox" "$tmp/bin/busybox"
install -m 644 inventory.sh "$tmp/lab"
cd "$tmp"
for name in sh uname cat sleep dmesg mount mkdir ln tr grep tail; do ln -s busybox "bin/$name"; done
for file in init bin/busybox bin/log-snapshot; do
    readelf -h "$file" | grep 'Machine:.*AArch64'
    if readelf -l "$file" | grep INTERP; then exit 1; fi
done
sh -n lab
find . -exec touch -h -d @0 {} +
find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 >"$out/lab.cpio.gz.tmp"
mv "$out/lab.cpio.gz.tmp" "$out/lab.cpio.gz"
