#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build the one-shot Cortex-M3 DCVS mailbox transport probe."""

from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory


here = Path(__file__).resolve().parent
with TemporaryDirectory() as work:
    root = Path(work)
    objects = []
    for source in ("dcvs-mailbox-entry.S", "dcvs-mailbox-probe.c",
                   "dcvs-mailbox.c", "hfi-v1-endpoint.c"):
        obj = root / (source + ".o")
        subprocess.run(["zig", "cc", "-target", "thumb-freestanding-eabi",
                        "-mcpu=cortex_m3", "-std=c11", "-Os", "-ffreestanding",
                        "-ffunction-sections", "-fdata-sections",
                        "-fno-unwind-tables", "-fno-asynchronous-unwind-tables",
                        "-c", here / source, "-o", obj], check=True)
        objects.append(obj)
    elf, binary = root / "probe.elf", root / "probe.bin"
    subprocess.run(["ld.lld", "-N", "--image-base=0", "-Ttext=0",
                    "--entry=vectors", "--gc-sections", *objects,
                    "-o", elf], check=True)
    subprocess.run(["zig", "objcopy", "-O", "binary", elf, binary], check=True)
    data = binary.read_bytes()
    if not 16 <= len(data) <= 0x4000 or len(data) % 4:
        raise SystemExit("unexpected probe image size")
    stack, entry = struct.unpack_from("<II", data)
    if stack != 0x44000 or not (entry & 1 and 8 <= (entry & ~1) < len(data)):
        raise SystemExit("unexpected probe vectors")
    words = struct.unpack(f"<{len(data) // 4}I", data)
    output = here / "dcvs-mailbox-probe.h"
    output.write_text("\n".join([
        "/* SPDX-License-Identifier: MIT */",
        "/* Generated from original DCVS mailbox probe sources. */",
        "static const u32 sunfish_dcvs_mailbox_code[] = {",
        *("\t" + ", ".join(f"0x{value:08x}" for value in words[i:i + 4]) + ","
          for i in range(0, len(words), 4)),
        "};", "",
    ]))
    print(f"{len(data)} bytes -> {output}")
