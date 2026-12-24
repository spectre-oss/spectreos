#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
out=$1
mkdir -p "$out"
python3 -B fixture.py "$out/../mainline" > "$out/linux_fixture.h"
flags=(-std=c11 -Wall -Wextra -Werror -I"$out")
cc "${flags[@]}" -fsanitize=address,undefined -fno-sanitize-recover=all hfi.c test.c -o "$out/check"
ASAN_OPTIONS=detect_leaks=0 "$out/check"
for pass in 1 2; do
    "${CLANG:-/usr/lib/llvm22/bin/clang}" "${flags[@]}" --target=arm-none-eabi -mcpu=cortex-m3 -mthumb \
        -ffreestanding -Oz -c hfi.c -o "$out/hfi-$pass.o"
done
cmp "$out/hfi-1.o" "$out/hfi-2.o"
test -z "$(nm -u "$out/hfi-1.o")"
aarch64-linux-gnu-gcc "${flags[@]}" -Os -static -s hfi.c test.c -o "$out/hfi-test"
