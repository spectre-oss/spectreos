# SPDX-License-Identifier: GPL-3.0-only
"""Validate the CPU control separately from a future accelerated test."""
from pathlib import Path
import re
import sys
import verify_display
import verify_gpu
from verify_link import require, verify


def check(data):
    verify_gpu.check(data)
    cpu = re.findall(rb";prime-lab cpu=([AB]) pixels=2527200 fb=(\d+)$", data, re.M)
    kms = re.findall(rb";frame=([AB]) fb=(\d+) checked=1$", data, re.M)
    require([item[0] for item in cpu] == [b"A", b"B"] and cpu * 2 == kms,
            "CPU readback does not match KMS framebuffer sequence")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    verify(folder, False)
    verify_display.verify(folder)
    check(max(folder.glob("snapshot-*.kmsg")).read_bytes())
    print("PASS CPU PRIME control only, 5054400 pixels, MSM 3D unavailable")
