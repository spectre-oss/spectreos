#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Download only the six license-marked source files in the local manifest.
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
dst=$(realpath ../../../../..)/dist/os/spectre-lab/fajita/inventory/sdm845
base=https://gitlab.com/sdm845-mainline/linux/-/raw/sdm845-6.16.7-r0
mkdir -p "$dst/dt-bindings/input"
cd "$dst"
while read -r hash path; do
    case "$path" in
        imx*.c|lc898217xc.c) upstream=drivers/media/i2c/$path ;;
        qcom-spmi-haptics.c) upstream=drivers/input/misc/$path ;;
        dt-bindings/input/qcom,spmi-haptics.h) upstream=include/$path ;;
        *) exit 2 ;;
    esac
    if [[ ! -e $path ]]; then
        tmp=$(mktemp "$dst/download.XXXXXXXX")
        curl -fsSL --retry 2 --max-time 30 "$base/$upstream" -o "$tmp"
        echo "$hash  $tmp" | sha256sum --quiet -c -
        mv "$tmp" "$path"
    fi
done < "$j/drivers.sha256"
sha256sum -c "$j/drivers.sha256"
