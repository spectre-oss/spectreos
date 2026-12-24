#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
p=$r/dist/os/evidence/sunfish-20261212/venv/bin/python
dtb="${1:?output DTB}"
profile=${2:-front}
[[ $profile == front || $profile == aux || $profile == main || $profile == dual ]]
cpp -P -nostdinc -undef -D__DTS__ -x assembler-with-cpp \
    -I"$w/mainline/arch/arm64/boot/dts/qcom" -I"$w/mainline/scripts/dtc/include-prefixes" \
    "$profile-id.dts" -o "$dtb.dts"
"$w/kernel/scripts/dtc/dtc" -I dts -O dtb -o "$dtb" "$dtb.dts"
"$p" -B test_profile.py "$dtb"
"$p" -B check_front.py "$dtb" "--$profile-id"
