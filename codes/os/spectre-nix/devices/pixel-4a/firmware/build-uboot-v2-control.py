#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Wrap an existing U-Boot payload and an explicit Sunfish DTB for a RAM boot test.

This diagnostic deliberately requires explicit local inputs. It does not
extract, download, or redistribute any Pixel firmware.
"""

import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", type=Path, required=True,
                        help="kernel payload unpacked from the historical U-Boot image")
    parser.add_argument("--dtb", type=Path, required=True,
                        help="Sunfish ABL-facing DTB, preferably source-built")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--ramdisk-kernel", type=Path)
    args = parser.parse_args()
    if args.output.name != "boot.img":
        parser.error("output must be named boot.img for AVB verification")
    for tool in ("mkbootimg", "avbtool"):
        if not shutil.which(tool):
            parser.error(f"missing {tool}")
    if not args.kernel.is_file() or not args.dtb.is_file():
        parser.error("kernel and DTB inputs must exist")
    if args.dtb.read_bytes()[:4] != b"\xd0\x0d\xfe\xed":
        parser.error("DTB input does not have an FDT header")
    if args.ramdisk_kernel and (args.ramdisk_kernel.stat().st_size > 0xf00000 or
                                args.kernel.stat().st_size + 0x8000 >= 0x1000000):
        parser.error("RAM payload exceeds reserved space")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([
        "mkbootimg", "--header_version", "2", "--pagesize", "4096",
        "--base", "0", "--kernel_offset", "0x8000",
        "--ramdisk_offset", "0x01000000" if args.ramdisk_kernel else "0",
        *(["--ramdisk", str(args.ramdisk_kernel)] if args.ramdisk_kernel else []),
        "--second_offset", "0",
        "--tags_offset", "0x100", "--dtb_offset", "0x01f00000",
        "--kernel", str(args.kernel), "--dtb", str(args.dtb),
        "-o", str(args.output),
    ], check=True)
    subprocess.run([
        "avbtool", "add_hash_footer", "--image", str(args.output),
        "--partition_name", "boot", "--partition_size", "67108864",
        "--algorithm", "NONE", "--hash_algorithm", "sha256",
        "--salt", "00",
    ], check=True)
    subprocess.run(["avbtool", "verify_image", "--image", str(args.output)],
                   check=True)
    print(f"sha256: {hashlib.sha256(args.output.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    main()
