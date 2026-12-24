# SPDX-License-Identifier: GPL-2.0-only
"""Run only our freestanding Cortex-M3 test build, with no mapped device I/O."""
from pathlib import Path
import subprocess
import sys
import tempfile
from unicorn import Uc, UC_ARCH_ARM, UC_MODE_THUMB, UC_MODE_MCLASS
from unicorn.arm_const import (UC_ARM_REG_R0, UC_ARM_REG_LR, UC_ARM_REG_SP,
                               UC_ARM_REG_PC, UC_CPU_ARM_CORTEX_M3)

out = Path(sys.argv[1]).resolve()
src = Path(__file__).resolve().parent
tools = Path("/usr/lib/llvm22/bin")
base = 0x10000
end = 0x2fff0
with tempfile.TemporaryDirectory() as work:
    tmp = Path(work)
    # Test-only C support. No syscalls, vendor images or hardware addresses.
    (tmp / "stdio.h").write_text("""
#define printf(...) ((void)0)
#define puts(...) ((void)0)
""")
    (tmp / "string.h").write_text("""
static void copy(void *d, const void *s, unsigned n) {
    for (unsigned i=0;i<n;i++) ((unsigned char *)d)[i]=((const unsigned char *)s)[i];
}
#define memcpy copy
""")
    (tmp / "support.c").write_text("""
#include "string.h"
void __aeabi_memcpy(void *d,const void *s,unsigned n) { copy(d,s,n); }
void __aeabi_memcpy4(void *d,const void *s,unsigned n) { copy(d,s,n); }
void __aeabi_memclr4(void *p,unsigned n) {
    for (unsigned i=0;i<n;i++) ((unsigned char *)p)[i]=0;
}
""")
    (tmp / "layout.ld").write_text("""
SECTIONS {
 . = 0x10000;
 .text : { *(.text.main) *(.text*) }
 .rodata : { *(.rodata*) }
 .data : { *(.data*) }
 .bss : { *(.bss*) }
 ASSERT(. < 0x20000, "test too large")
}
""")
    for unit in (tmp / "support.c", src / "test.c"):
        subprocess.run([tools / "clang", "--target=arm-none-eabi", "-mcpu=cortex-m3",
                        "-mthumb", "-ffreestanding", "-ffunction-sections", "-Oz",
                        "-I", tmp, "-I", out, "-c", unit, "-o", tmp / (unit.stem+".o")], check=True)
    subprocess.run([tools / "ld.lld", "-T", tmp / "layout.ld", "--oformat=binary",
                    tmp / "test.o", tmp / "support.o", out / "hfi-1.o", "-o", tmp / "test.bin"], check=True)
    cpu = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
    cpu.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M3)
    cpu.mem_map(base, 0x20000)
    cpu.mem_write(base, (tmp / "test.bin").read_bytes())
    cpu.reg_write(UC_ARM_REG_SP, end-16)
    cpu.reg_write(UC_ARM_REG_LR, end|1)
    cpu.emu_start(base|1, end, timeout=10000000, count=50000000)
    if cpu.reg_read(UC_ARM_REG_PC)!=end or cpu.reg_read(UC_ARM_REG_R0)!=0:
        raise RuntimeError("Cortex-M3 self-test failed or timed out")
    print("PASS emulated Cortex-M3 startup protocol, no device I/O")
