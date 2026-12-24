#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Exercise the Linux GMU startup tail with simulated power status only."""
from pathlib import Path
import subprocess
import sys
import tempfile

source = Path(sys.argv[1]).read_text()
start = source.index("int a6xx_sptprac_enable(")
enable = source[start:source.index("\n}", start)+2]
start = source.index("static int a6xx_gmu_fw_start(")
start = source.index("ret = a6xx_gmu_start(gmu);", start)
boot = source[start:source.index("\n}", start)+2]

program = r"""
#include <assert.h>
#include <errno.h>
typedef unsigned int u32;
struct a6xx_gmu { int legacy, idle_level; };
static int writes, polls, errors, hfi, rail_error;
static u32 status;
#define GMU_IDLE_STATE_ACTIVE 0
#define WARN_ON(x) assert(!(x))
#define DRM_DEV_ERROR(...) (++errors)
#define gmu_write(gmu, reg, value) (++writes)
#define gmu_poll_timeout(gmu, reg, val, ready, delay, limit) \
    (assert((delay) > 0 && (limit) > 0), ++polls, (val) = status, \
     (ready) ? 0 : -ETIMEDOUT)
#define a6xx_gmu_start(gmu) 0
#define a6xx_gmu_gfx_rail_on(gmu) rail_error
#define a6xx_gmu_hfi_start(gmu) (++hfi, 0)
#define wmb() ((void)0)
""" + enable + """
static int start(struct a6xx_gmu *gmu) {
    int ret;
""" + boot + r"""
static void check(int legacy, int idle, int rail, u32 value, int expected, int manual)
{
    struct a6xx_gmu gmu = {legacy, idle};
    writes = polls = errors = hfi = 0;
    status = value;
    rail_error = rail;
    int result = start(&gmu);
    assert(result == expected);
    assert(writes == manual && polls == manual);
    assert(errors == (expected == -ETIMEDOUT));
    assert(hfi == (expected == 0));
}
int main(void)
{
    check(1, 0, 0, 0x28, 0, 1);
    check(1, 0, 0, 0, -ETIMEDOUT, 1);
    check(1, 0, 0, 0x08, -ETIMEDOUT, 1);
    check(1, 0, -EIO, 0x28, -EIO, 0);
    check(1, 1, 0, 0, 0, 0);
    check(0, 0, 0, 0, 0, 0);
}
"""
with tempfile.TemporaryDirectory() as work:
    exe = Path(work) / "power"
    subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-fsanitize=undefined",
                    "-fno-sanitize-recover=all", "-x", "c", "-", "-o", exe],
                   input=program, text=True, check=True)
    subprocess.run([exe], check=True)
print("PASS six GMU startup cases including no HFI after power timeout")
