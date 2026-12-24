#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Exercise the local Linux Adreno firmware lookup with name-only fixtures."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile

src = Path(sys.argv[1]) / "drivers/gpu/drm/msm/adreno"
loader = (src / "adreno_gpu.c").read_text()
catalog = (src / "a6xx_catalog.c").read_text().split('.machine = "qcom,sm7150",', 1)[1]
entry = catalog.split(".gmem", 1)[0]
assert "ADRENO_CHIP_IDS(0x06010800)" in entry and ".revn = 618," in entry
fw = entry.split(".fw = ", 1)[1].strip().rstrip(",")
header = (src / "adreno_gpu.h").read_text()
for i, kind in enumerate(("SQE", "GMU")):
    assert re.search(rf"ADRENO_FW_{kind}\s*=\s*{i},", header)
start = loader.index("const struct firmware *\nadreno_request_fw(")
end = loader.index("\n}", loader.index("int adreno_load_fw(", start)) + 2
program = r"""
#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
enum { ADRENO_FW_SQE, ADRENO_FW_GMU };
enum { FW_LOCATION_UNKNOWN, FW_LOCATION_NEW, FW_LOCATION_LEGACY, FW_LOCATION_HELPER };
struct info { const char *fw[2]; };
struct firmware { int dummy; };
struct drm_device { void *dev; };
struct device_node { int dummy; };
struct adreno_gpu {
    struct { struct drm_device *dev; } base;
    struct info *info;
    int fwloc, wrapper;
    const struct firmware *fw[2];
};
static struct device_node node;
static struct firmware token;
static int refs, calls, available, mixed_errors;
static const char *override;
#define ARRAY_SIZE(x) (sizeof(x)/sizeof((x)[0]))
#define IS_ERR(x) ((uintptr_t)(x) >= (uintptr_t)-4095)
#define PTR_ERR(x) ((int)(intptr_t)(x))
#define ERR_PTR(x) ((void *)(intptr_t)(x))
#define DRM_DEV_INFO(...) ((void)drm)
static char error_log[256];
#define DRM_DEV_ERROR(dev,...) snprintf(error_log,sizeof(error_log),__VA_ARGS__)
#define kfree free
#define of_parse_phandle(...) (++refs, &node)
#define of_node_put(n) do { assert((n)==&node && refs==1); refs--; } while(0)
#define of_property_read_string(n,key,out) (*(out)=override)
#define adreno_has_gmu_wrapper(g) ((g)->wrapper)
#define request_firmware_direct(f,n,d) lookup(f,n,0)
#define request_firmware(f,n,d) lookup(f,n,1)
static char *kasprintf(int flags, const char *fmt, const char *name) {
    char *result;
    assert(asprintf(&result,fmt,name)>0);
    return result;
}
#define GFP_KERNEL 0
static int lookup(const struct firmware **out, const char *name, int helper) {
    int bit = 0;
    if (!strcmp(name,"qcom/a630_sqe.fw")) bit=helper?4:1;
    if (!strcmp(name,"a630_sqe.fw")) bit=2;
    if (!strcmp(name,"qcom/a630_gmu.bin")) bit=helper?32:8;
    if (!strcmp(name,"a630_gmu.bin")) bit=16;
    if (!strcmp(name,"board/gmu") && !helper) bit=64;
    assert(bit && !(calls&bit));
    calls |= bit;
    if (mixed_errors)
        return bit == 1 ? -EACCES : bit == 2 ? -ENOENT : -ETIMEDOUT;
    if (!(available&bit)) return -ENOENT;
    *out=&token;
    return 0;
}
""" + loader[start:end] + """
static struct info info = { .fw = """ + fw + r""" };
static void run(int wrapper, int files, const char *dt, int expected, int rc) {
    struct drm_device drm={};
    struct adreno_gpu gpu={.info=&info,.wrapper=wrapper,.base.dev=&drm};
    available=files;
    override=dt;
    calls=0;
    assert(adreno_load_fw(&gpu)==rc && calls==expected && !refs);
    if (!rc) {
        assert(gpu.fw[0]==&token && (wrapper?!gpu.fw[1]:gpu.fw[1]==&token));
        calls=0;
        assert(!adreno_load_fw(&gpu) && !calls && !refs);
    }
}
int main(void) {
    run(0,0,NULL,7,-ENOENT);
    run(1,0,NULL,7,-ENOENT);
    run(0,1,NULL,9,-ENOENT);
    run(1,1,NULL,1,0);
    run(0,9,NULL,9,0);
    run(0,18,NULL,19,0);
    run(0,36,NULL,39,0);
    run(0,17,NULL,9,-ENOENT);
    run(0,9,"board/gmu",65,-ENOENT);
    run(0,65,"board/gmu",65,0);
    run(1,1,"board/gmu",1,0);
    mixed_errors=1;
    run(0,0,NULL,7,-ENOENT);
    char expected[256];
    snprintf(expected,sizeof(expected),
             "failed to load a630_sqe.fw: preferred=%d legacy=%d helper=%d\n",
             -EACCES,-ENOENT,-ETIMEDOUT);
    assert(!strcmp(error_log,expected));
    puts("PASS mixed lookup errors retained in diagnostic");
    puts("PASS 11 Adreno lookup cases including wrapper, paths, override, cache and references");
}
"""
with tempfile.TemporaryDirectory() as tmp:
    exe = Path(tmp) / "loader"
    subprocess.run(["cc", "-Wall", "-Werror", "-x", "c", "-", "-o", exe],
                   input=program, text=True, check=True)
    subprocess.run([exe], check=True)
