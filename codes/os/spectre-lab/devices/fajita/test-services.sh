#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
tmp=$(mktemp -d)
trap 'rm -f "$tmp/test" "$tmp/board.c" "$tmp/board"; rmdir "$tmp"' EXIT
qemu=$r/dist/os/evidence/sunfish-20261212/continuation/usr/bin/qemu-aarch64-static
build=(aarch64-linux-gnu-gcc -Wall -Wextra -Werror -Os -static)
"${build[@]}" test-services.c -o "$tmp/test"
"$qemu" "$tmp/test"
python3 - "$w" "$tmp/board.c" <<'PY'
from pathlib import Path
import json, hashlib, sys, re
w = Path(sys.argv[1])
src = w / 'inventory/services'
index = json.loads((w / 'inventory/fp58/tree.json').read_text())
for name in ['include/linux/project_info.h','drivers/soc/qcom/project_info.c','include/soc/qcom/smem.h']:
    data = (src / Path(name).name).read_bytes()
    actual = hashlib.sha1(f'blob {len(data)}\0'.encode() + data).hexdigest()
    if not any(row['path'] == name and row['sha'] == actual for row in index['tree']):
        raise ValueError(name)
if 'SMEM_PROJECT_INFO = 136,' not in (src/'smem.h').read_text():
    raise ValueError('project metadata ID')
header = (src/'project_info.h').read_text()
layouts = re.findall(r'struct project_info(?:_v2)? \{.*?\};', header, re.S)
if len(layouts) != 2:
    raise ValueError('reference layouts')
program = '''
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <assert.h>
typedef uint32_t uint32;
typedef uint8_t u8;
static const void *input;
static size_t length;
#define __init
#define of_machine_is_compatible(s) (!strcmp(s,"oneplus,fajita"))
#define QCOM_SMEM_HOST_ANY (-1)
#define IS_ERR_OR_NULL(p) (!(p))
#define pr_info printf
#define late_initcall_sync(x)
static const void *qcom_smem_get(int host, int id, size_t *size) {
    assert(host == -1 && id == 136);
    *size = length;
    return input;
}
static uint32_t get_unaligned_le32(const u8 *p) {
    uint32_t value;
    memcpy(&value, p, sizeof(value));
    return value;
}
'''
program += '\n'.join(layouts) + '\n'
program += re.sub(r'^#include .*$', '', Path('fajita-board.c').read_text(), flags=re.M)
program += '''
int main(void) {
    struct project_info a = {.hw_version=31, .rf_v1=1, .rf_v2=2, .rf_v3=3, .a_board_version=2};
    struct project_info_v2 b = {.hw_version=44, .rf_v1=4, .rf_v2=5, .rf_v3=6, .a_board_version=3};
    input=&a; length=sizeof(a); fajita_board_sample();
    input=&b; length=sizeof(b); fajita_board_sample();
    length=4; fajita_board_sample();
    input=NULL; fajita_board_sample();
}
'''
Path(sys.argv[2]).write_text(program)
PY
"${build[@]}" "$tmp/board.c" -o "$tmp/board"
"$qemu" "$tmp/board" | diff -u - <(cat <<'EXPECTED'
lab-board size=68 hw=31 rf1=1 rf2=2 rf3=3 aboard=2
lab-board size=128 hw=44 rf1=4 rf2=5 rf3=6 aboard=3
lab-board unknown-layout size=4
lab-board unavailable
EXPECTED
)
echo 'PASS OnePlus source hashes, two ARM64 layouts and two failure paths'
