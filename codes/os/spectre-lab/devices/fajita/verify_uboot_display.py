#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Verify the display sequence independently of USB recovery and human observation."""
from pathlib import Path
import re
import sys
from frames import coverage


def verify(folder):
    report = set((folder / "report").read_text().splitlines())
    required = {"lab_stage=uboot-early-f8c04469", "model=OnePlus 6T", "storage=disabled",
                "kernel=7.4.0-rc4-fajita-lab", "drm_configured=1080x2340,60Hz,172942kHz",
                "drm_active=1"}
    if required - report:
        raise ValueError(f"missing report fields {required - report}")
    log = b""
    snapshots = sorted(folder.glob("snapshot-*.kmsg"))
    for path in snapshots:
        data = path.read_bytes()
        first, last, gaps = coverage(data)
        if first or gaps or not data.startswith(log) or not data.endswith(b"KMSG_END\n"):
            raise ValueError(f"invalid cumulative snapshot {path.name}")
        log = data.removesuffix(b"KMSG_END\n")
    steps = [
        r"frame=A fb=(\d+) checked=1 original=(\d+)",
        r"panel-dim original=(\d+) read=(\d+)",
        r"panel-bright read=(\d+)",
        r"power-lab blank=1",
        r"power-lab alarm-fired=1",
        r"power-lab wake=1",
        r"frame=B fb=(\d+) checked=1",
        r"restored=1 fb=(\d+)",
        r"panel-final read=(\d+)",
    ]
    times, values = [], []
    for step in steps:
        matches = re.findall(r"(?m)^\d+,\d+,(\d+),[^;\n]+;" + step + "$",
                             log.decode(errors="replace"))
        if len(matches) != 1:
            raise ValueError(f"missing or duplicate {step}")
        row = matches[0]
        stamp, *fields = map(int, (row,) if isinstance(row, str) else row)
        times.append(stamp)
        values.extend(fields)
    a, start, level, dim, bright, b, restored, final = values
    if len({a, b, start}) != 3 or start != restored:
        raise ValueError("unexpected framebuffer IDs or restore")
    if not (8 <= level <= 1023 and dim == level // 4 and level == bright == final):
        raise ValueError("brightness sequence failed")
    if times != sorted(times) or not 3900000 <= times[4]-times[3] <= 5100000:
        raise ValueError("unexpected ordering or blank interval")
    if times[2]-times[1] < 2900000 or times[7]-times[6] < 6900000:
        raise ValueError("short dim or frame B interval")
    print(f"PASS display only, FB {start}/{a}/off/{b}/{restored}, brightness "
          f"{level}/{dim}/{final}, {len(snapshots)} snapshots through {last}")


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
