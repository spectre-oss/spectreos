#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Execute the linked GMU image against a KGSL four-ring table in Unicorn."""

from pathlib import Path
import re
import struct
import subprocess
from tempfile import TemporaryDirectory

from unicorn import UC_ARCH_ARM, UC_MODE_MCLASS, UC_MODE_THUMB, Uc
from unicorn.arm_const import UC_ARM_REG_SP


ROOT = Path(__file__).resolve().parent
IOVA = 0x20000
MAILBOX = 0x40100


def write_words(cpu, address, *values):
    cpu.mem_write(address, struct.pack(f"<{len(values)}I", *values))


def read_words(cpu, address, count):
    return struct.unpack(f"<{count}I", cpu.mem_read(address, count * 4))


with TemporaryDirectory() as work:
    binary = Path(work) / "probe.bin"
    subprocess.run(["python3", ROOT / "build-kgsl-probe.py", binary], check=True)
    image = binary.read_bytes()

stack, reset = struct.unpack_from("<II", image)
assert stack == 0x44000 and reset & 1
cpu = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
cpu.mem_map(0, 0x4000)
cpu.mem_map(IOVA, 0x5000)
cpu.mem_map(0x40000, 0x4000)
cpu.mem_write(0, image)
cpu.reg_write(UC_ARM_REG_SP, stack)
write_words(cpu, IOVA, 0, 54, 6, 12, 4, 4)
for index, kind in enumerate((0xa00, 0xa04, 0x2805, 0x1401)):
    write_words(cpu, IOVA + (6 + index * 12) * 4,
                0 if index == 3 else 1, IOVA + (56 + index * 1024) * 4,
                kind, 1024, 0, 0, 1, 1, 1, 0, 0, 0)
write_words(cpu, IOVA + (56 + 0 * 1024) * 4,
            0x00100500, 0, 0x30000, 16384, 1, 0x00200201, 0x100a0000)
write_words(cpu, IOVA + (6 + 0 * 12 + 11) * 4, 7)
write_words(cpu, MAILBOX, IOVA, 0)
cpu.emu_start(reset, 0x4000, count=10000)
assert read_words(cpu, MAILBOX + 4, 1) == (0x80000202,), hex(read_words(cpu, MAILBOX + 4, 1)[0])
assert read_words(cpu, IOVA + (6 + 0 * 12 + 10) * 4, 1) == (7,)
assert read_words(cpu, IOVA + (6 + 1 * 12 + 11) * 4, 1) == (7,)
assert read_words(cpu, IOVA + (56 + 1024) * 4, 7) == (
    0x0012037e, 0x00100500, 0, 0x0022047e, 0x00200201, 0, 0x10000000)
read_before = read_words(cpu, IOVA + (6 + 0 * 12 + 10) * 4, 1)
write_before = read_words(cpu, IOVA + (6 + 1 * 12 + 11) * 4, 1)
write_words(cpu, IOVA + (6 + 2 * 12 + 2) * 4, 0x2804)
write_words(cpu, MAILBOX + 4, 0)
cpu.reg_write(UC_ARM_REG_SP, stack)
cpu.emu_start(reset, 0x4000, count=10000)
assert read_words(cpu, MAILBOX + 4, 1) == (0x80000000,)
assert read_words(cpu, IOVA + (6 + 0 * 12 + 10) * 4, 1) == read_before
assert read_words(cpu, IOVA + (6 + 1 * 12 + 11) * 4, 1) == write_before

write_words(cpu, IOVA + (6 + 2 * 12 + 2) * 4, 0x2805)
write_words(cpu, IOVA + (56 + 7) * 4, 0x00300201, 0x20000000)
write_words(cpu, IOVA + (6 + 0 * 12 + 11) * 4, 9)
write_words(cpu, MAILBOX + 4, 0)
cpu.reg_write(UC_ARM_REG_SP, stack)
cpu.emu_start(reset, 0x4000, count=10000)
assert read_words(cpu, MAILBOX + 4, 1) == (0x80000003,), hex(read_words(cpu, MAILBOX + 4, 1)[0])
assert read_words(cpu, IOVA + (6 + 0 * 12 + 10) * 4, 1) == read_before
assert read_words(cpu, IOVA + (6 + 1 * 12 + 11) * 4, 1) == write_before

write_words(cpu, IOVA + (56 + 7) * 4, 0x0030010a)
write_words(cpu, IOVA + (6 + 0 * 12 + 11) * 4, 8)
write_words(cpu, MAILBOX + 4, 0)
cpu.reg_write(UC_ARM_REG_SP, stack)
cpu.emu_start(reset, 0x4000, count=10000)
assert read_words(cpu, MAILBOX + 4, 1) == (0x80000004,)
assert read_words(cpu, IOVA + (6 + 0 * 12 + 10) * 4, 1) == read_before
assert read_words(cpu, IOVA + (6 + 1 * 12 + 11) * 4, 1) == write_before

# The linked image has no hardware callback, so a valid runtime vote stays pending.
write_words(cpu, IOVA + (56 + 7) * 4, 0x0040041e, 1, 5, 255)
write_words(cpu, IOVA + (6 + 0 * 12 + 11) * 4, 11)
write_words(cpu, MAILBOX + 4, 0)
cpu.reg_write(UC_ARM_REG_SP, stack)
cpu.emu_start(reset, 0x4000, count=10000)
assert read_words(cpu, MAILBOX + 4, 1) == (0x80000004,)
assert read_words(cpu, IOVA + (6 + 0 * 12 + 10) * 4, 1) == read_before
assert read_words(cpu, IOVA + (6 + 1 * 12 + 11) * 4, 1) == write_before


def captured_words(name, length):
    source = (ROOT / "pixel-hfi-vote-fixture.h").read_text()
    match = re.search(rf"{name}\[{length}\] = \{{(.*?)\}};", source, re.S)
    assert match
    result = [int(value, 16) for value in re.findall(r"0x[0-9a-f]{8}", match[1])]
    assert len(result) == length
    return result


for name, length in (("pixel_perf_words", 43), ("pixel_bw_words", 160)):
    table_cpu = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
    table_cpu.mem_map(0, 0x4000)
    table_cpu.mem_map(IOVA, 0x5000)
    table_cpu.mem_map(0x40000, 0x4000)
    table_cpu.mem_write(0, image)
    table_cpu.reg_write(UC_ARM_REG_SP, stack)
    write_words(table_cpu, IOVA, 0, 54, 6, 12, 4, 4)
    for index, kind in enumerate((0xa00, 0xa04, 0x2805, 0x1401)):
        write_words(table_cpu, IOVA + (6 + index * 12) * 4,
                    0 if index == 3 else 1, IOVA + (56 + index * 1024) * 4,
                    kind, 1024, 0, 0, 1, 1, 1, 0, 0, 0)
    write_words(table_cpu, IOVA + 56 * 4, *captured_words(name, length))
    write_words(table_cpu, IOVA + (6 + 11) * 4, length)
    write_words(table_cpu, MAILBOX, IOVA, 0)
    table_cpu.emu_start(reset, 0x4000, count=10000)
    assert read_words(table_cpu, MAILBOX + 4, 1) == (0x80000004,)
    assert read_words(table_cpu, IOVA + (6 + 10) * 4, 1) == (0,)
    assert read_words(table_cpu, IOVA + (6 + 12 + 11) * 4, 1) == (0,)

print("KGSL Cortex-M3 image: INIT/version, incompatible-major, table and runtime-vote checks passed")
