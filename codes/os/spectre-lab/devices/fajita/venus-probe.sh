#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tools=$r/dist/os/evidence/sunfish-20261212
m=$w/venus-vectors
mkdir -p "$m"
"$tools/venv/bin/python" -B venus-check.py
python3 -B venus-fixture.py "$w" > "$m/venus-fixture.inc"
cc=(aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static -s)
"${cc[@]}" -I"$m" test-venus.c -o "$m/test-venus"
"$tools/continuation/usr/bin/qemu-aarch64-static" "$m/test-venus" | tail -1
"${cc[@]}" venus-enum.c -o "$m/venus-enum"
