#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
set -eu
cd "$(dirname "$0")"
out=$(mktemp -d)
flags=(-Wall -Wextra -Werror -fsanitize=undefined -fno-sanitize-recover=all)
cc "${flags[@]}" query.c -o "$out/query"
"$out/query"
cc "${flags[@]}" frames.c -lEGL -lGLESv2 -lgbm -o "$out/frames"
LIBGL_ALWAYS_SOFTWARE=1 MESA_SHADER_CACHE_DISABLE=true "$out/frames"
