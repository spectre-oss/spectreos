#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Rebuild original SQE probes and verify their checked-in images."""

import argparse
from pathlib import Path
import re
import struct
import subprocess
from tempfile import TemporaryDirectory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("assembler", type=Path, help="Mesa qrisc-asm executable")
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    with TemporaryDirectory(prefix="sunfish-sqe-") as temporary:
        for stem, size in (("boot-probe", 48), ("packet-probe", 424),
                           ("kgsl-packet-probe", 540),
                           ("kgsl-lock-probe", 716),
                           ("kgsl-reglist-probe", 736),
                           ("mainline-packet-probe", 1004)):
            expected = (here / (stem + ".fw")).read_bytes()
            if len(expected) != size or struct.unpack_from("<I", expected)[0] != 0:
                parser.error(f"{stem} image has an unexpected container size or header")
            if struct.unpack_from("<I", expected, 4)[0] != 0x016EE001:
                parser.error(f"{stem} image lacks the A630 QRisc version word")
            rebuilt = Path(temporary) / (stem + ".fw")
            subprocess.run([args.assembler.resolve(), here / (stem + ".asm"), rebuilt],
                           check=True)
            if rebuilt.read_bytes() != expected:
                parser.error(f"the checked-in {stem} image differs from its source")
            if stem == "boot-probe":
                patch = (here / "android-sqe-register-probe.patch").read_text()
                match = re.search(r"static const u32 program\[\] = \{(.*?)\};", patch, re.S)
                if not match:
                    parser.error("the Android probe patch lacks its program array")
                words = [int(value, 16) for value in
                         re.findall(r"0x[0-9a-fA-F]+", match.group(1))]
                embedded = struct.pack("<" + "I" * len(words), *words)
                if embedded != expected[4:]:
                    parser.error("the Android probe does not embed boot-probe.asm")
            if stem == "kgsl-packet-probe":
                header = (here / "sunfish-sqe-packet-program.h").read_text()
                match = re.search(r"sunfish_sqe_packet_program\[\] = \{(.*?)\};", header, re.S)
                if not match:
                    parser.error("the KGSL packet program header lacks its word array")
                words = [int(value, 16) for value in
                         re.findall(r"0x[0-9a-fA-F]+", match.group(1))]
                embedded = struct.pack("<" + "I" * len(words), *words)
                if embedded != expected[4:]:
                    parser.error("the KGSL packet program header differs from its source")
            print(f"{stem}: source and image match ({size} bytes)")


if __name__ == "__main__":
    main()
