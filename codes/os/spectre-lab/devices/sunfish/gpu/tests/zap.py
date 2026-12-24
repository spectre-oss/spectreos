#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Exercise the actual Adreno ZAP dispatcher with simulated loader results."""
from pathlib import Path
import subprocess
import sys
import tempfile

source = Path(sys.argv[1]).read_text()
start = source.index("int adreno_zap_shader_load(")
dispatcher = source[start:source.index("\n}", start) + 2]
program = r"""
#include <assert.h>
#include <errno.h>
#include <stdbool.h>
#include <string.h>
typedef unsigned u32;
struct msm_gpu { int unused; };
struct info { const char *zapfw; };
struct adreno_gpu { struct info *info; };
static struct info info = { "test" };
static struct adreno_gpu adreno = { &info };
#define to_adreno_gpu(gpu) (&adreno)
static bool sunfish, zap_available;
static int result, calls;
#define of_machine_is_compatible(name) (sunfish && !strcmp(name, "google,sunfish"))
#define DRM_DEV_ERROR(...) ((void)0)
static int zap_shader_load_mdt(struct msm_gpu *gpu, const char *name, u32 id)
{
    assert(gpu && name == info.zapfw && id == 13);
    calls++;
    if (result == -EOPNOTSUPP)
        zap_available = false;
    return result;
}
""" + dispatcher + r"""
int main(void)
{
    struct msm_gpu gpu = {0};
    sunfish = zap_available = true;
    result = -EOPNOTSUPP;
    assert(adreno_zap_shader_load(&gpu, 13) == -EOPNOTSUPP);
    assert(adreno_zap_shader_load(&gpu, 13) == -EOPNOTSUPP);
    assert(calls == 2);
    result = -ENODEV;
    assert(adreno_zap_shader_load(&gpu, 13) == -EIO);
    result = -ENOENT;
    assert(adreno_zap_shader_load(&gpu, 13) == -ENOENT);
    result = -EACCES;
    assert(adreno_zap_shader_load(&gpu, 13) == -EACCES);
    result = 0;
    assert(adreno_zap_shader_load(&gpu, 13) == 0);
    assert(calls == 6);
    sunfish = false;
    zap_available = false;
    assert(adreno_zap_shader_load(&gpu, 13) == -ENODEV);
    assert(calls == 6);
    zap_available = true;
    assert(adreno_zap_shader_load(&gpu, 13) == 0);
    assert(calls == 7);
}
"""
with tempfile.TemporaryDirectory() as work:
    exe = Path(work) / "zap"
    subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-fsanitize=undefined",
                    "-fno-sanitize-recover=all", "-x", "c", "-", "-o", exe],
                   input=program, text=True, check=True)
    subprocess.run([exe], cwd=work, check=True)
print("PASS simulated ZAP dispatch, mandatory retries and optional-board control")
