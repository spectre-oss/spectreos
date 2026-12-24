#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build the one-shot read-only Sunfish GMU DTCM mapping probe."""

from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory


here = Path(__file__).resolve().parent
with TemporaryDirectory() as work:
    root = Path(work)
    obj, elf, binary = (root / name for name in ("probe.o", "probe.elf", "probe.bin"))
    subprocess.run(["zig", "cc", "-target", "thumb-freestanding-eabi",
                    "-mcpu=cortex_m3", "-c", here / "dcvs-dtcm-map-probe.S",
                    "-o", obj], check=True)
    subprocess.run(["ld.lld", "-N", "--image-base=0", "-Ttext=0",
                    "--entry=vectors", obj, "-o", elf], check=True)
    subprocess.run(["zig", "objcopy", "-O", "binary", elf, binary], check=True)
    data = binary.read_bytes()
    if not 16 <= len(data) <= 256 or len(data) % 4:
        raise SystemExit("unexpected probe image size")
    stack, entry = struct.unpack_from("<II", data)
    if stack != 0x44000 or not (entry & 1 and 8 <= (entry & ~1) < len(data)):
        raise SystemExit("unexpected probe vectors")
    words = struct.unpack(f"<{len(data) // 4}I", data)
    output = here / "dcvs-dtcm-map-probe.h"
    output.write_text("\n".join([
        "/* SPDX-License-Identifier: MIT */",
        "/* Generated from dcvs-dtcm-map-probe.S. */",
        "static const u32 sunfish_dcvs_dtcm_code[] = {",
        *("\t" + ", ".join(f"0x{value:08x}" for value in words[i:i + 4]) + ","
          for i in range(0, len(words), 4)),
        "};", "",
    ]))
    print(f"{len(data)} bytes -> {output}")
