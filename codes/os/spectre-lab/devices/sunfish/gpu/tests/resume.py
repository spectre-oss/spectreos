#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Fault-inject runtime PM into the Linux GMU resume and unwind paths."""
from pathlib import Path
import subprocess
import sys
import tempfile

source = Path(sys.argv[1]).read_text()


def section(begin, end):
    start = source.index(begin)
    return source[start:source.index(end, start)]


program = r"""
#include <assert.h>
#include <errno.h>
#include <stdbool.h>
struct device { int error, refs, gets; };
struct a6xx_gmu { struct device *dev, *gxpd; };
static int family, clocks, clock_error;
#define ADRENO_8XX_GEN1 8
#define IS_ERR_OR_NULL(x) (!(x))
static int pm_runtime_get_sync(struct device *d)
{
    d->refs++;
    d->gets++;
    return d->error;
}
static inline int pm_runtime_resume_and_get(struct device *d)
{
    int ret = pm_runtime_get_sync(d);
    if (ret < 0) {
        d->refs--;
        return ret;
    }
    return 0;
}
static void pm_runtime_put(struct device *d) { assert(d->refs-- > 0); }
static void a6xx_gmu_gxpd_put(struct a6xx_gmu *gmu)
{
    if (family < 8 && gmu->gxpd)
        pm_runtime_put(gmu->gxpd);
}
static int a6xx_gmu_gxpd_get(struct a6xx_gmu *gmu)
{
""" + section("if (IS_ERR_OR_NULL(gmu->gxpd))", "\n}").replace(
    "adreno_gpu->info->family", "family") + r"""
}
static int resume(struct a6xx_gmu *gmu)
{
    int ret;
""" + section("/* Turn on the resources */", "/* Use a known rate") + r"""
    clocks++;
    ret = clock_error;
    if (ret)
        goto rpm_put;
    return 0;
""" + section("rpm_put:\n\ta6xx_gmu_gxpd_put(gmu);", "\n}") + r"""
}
static void check(int gen, bool gx, int a, int b, int c, int expected)
{
    struct device main = {.error = a}, graphics = {.error = b};
    struct a6xx_gmu gmu = {&main, gx ? &graphics : 0};
    family = gen;
    clocks = 0;
    clock_error = c;
    int result = resume(&gmu);
    bool acquire = gx && gen < 8 && a >= 0;
    assert(result == expected);
    assert(clocks == (a >= 0 && (!acquire || b >= 0)));
    assert(main.gets == 1 && graphics.gets == acquire);
    assert(main.refs == !result && graphics.refs == (acquire && !result));
}
int main(void)
{
    check(6, true, -EIO, 0, 0, -EIO);
    check(6, true, 0, -EAGAIN, 0, -EAGAIN);
    check(6, true, 0, 0, -EINVAL, -EINVAL);
    check(6, true, 0, 0, 0, 0);
    check(7, true, 1, 1, 0, 0);
    check(6, false, 0, -EIO, 0, 0);
    check(8, true, 0, -EIO, 0, 0);
}
"""
with tempfile.TemporaryDirectory() as work:
    exe = Path(work) / "resume"
    subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-fsanitize=undefined",
                    "-fno-sanitize-recover=all", "-x", "c", "-", "-o", exe],
                   input=program, text=True, check=True)
    subprocess.run([exe], cwd=work, check=True)
print("PASS seven simulated GMU resume cases")
