#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build a RAM-only Sunfish KGSL HFI diagnostic image, never flash it."""

import argparse
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory


SOURCE = Path(__file__).resolve().parent
TARGET = ["zig", "cc", "-target", "thumb-freestanding-eabi", "-mcpu=cortex_m3"]


def build(output, layout="kgsl"):
    with TemporaryDirectory() as work:
        root = Path(work)
        objects = []
        if layout == "mainline":
            sources = ("mainline-entry.S", "mainline-hfi-layout.c", "hfi-v1-endpoint.c")
        else:
            sources = ("kgsl-entry.S", "kgsl-hfi-layout.c", "hfi-v1-endpoint.c")
        for name in sources:
            obj = root / (name + ".o")
            subprocess.run([*TARGET, "-Os", "-ffreestanding", "-fno-unwind-tables",
                            "-fno-asynchronous-unwind-tables", "-c", SOURCE / name,
                            "-o", obj], check=True)
            objects.append(obj)
        elf = root / "probe.elf"
        binary = root / "probe.bin"
        subprocess.run(["ld.lld", "-N", "--image-base=0", "-Ttext=0",
                        "--entry=vectors", *objects, "-o", elf], check=True)
        subprocess.run(["zig", "objcopy", "-O", "binary", elf, binary], check=True)
        payload = binary.read_bytes()
        if not 8 <= len(payload) <= 0x4000 or len(payload) % 4:
            raise ValueError("image must be word-aligned and fit GMU ITCM")
        stack, reset = struct.unpack_from("<II", payload)
        if stack != 0x44000 or not (reset & 1 and 8 <= (reset & ~1) < len(payload)):
            raise ValueError("unexpected Cortex-M3 reset vectors")
        if output.suffix == ".h":
            words = struct.unpack(f"<{len(payload) // 4}I", payload)
            lines = ["/* SPDX-License-Identifier: MIT */",
                     f"/* Generated from the independent Sunfish {layout} GMU probe. */",
                     f"static const u32 sunfish_{layout}_hfi_code[] = {{"]
            lines.extend("\t" + ", ".join(f"0x{word:08x}" for word in words[i:i + 4]) + ","
                         for i in range(0, len(words), 4))
            output.write_text("\n".join([*lines, "};", ""]), encoding="ascii")
        else:
            output.write_bytes(payload)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--layout", choices=("kgsl", "mainline"), default="kgsl")
    parser.add_argument("output", type=Path, help=".bin for raw ITCM or .h for u32 array")
    args = parser.parse_args()
    build(args.output, args.layout)
