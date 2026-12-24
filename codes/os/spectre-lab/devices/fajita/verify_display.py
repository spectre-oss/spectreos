#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Verify CRTC evidence separately from USB stability and visual observation."""
from pathlib import Path
import re
import sys
from frames import coverage


def verify(folder):
    report = (folder / "report").read_text().splitlines()
    required = {"model=OnePlus 6T", "storage=disabled", "kernel=7.4.0-rc4-fajita-lab",
                "drm_configured=1080x2340,60Hz,172942kHz", "drm_active=1"}
    if not required.issubset(report):
        raise ValueError("unexpected inventory")
    previous = b""
    for snapshot in sorted(folder.glob("snapshot-*.kmsg")):
        data = snapshot.read_bytes()
        first, last, gaps = coverage(data)
        if first or gaps or not data.startswith(previous) or not data.endswith(b"KMSG_END\n"):
            raise ValueError("incomplete or conflicting capture")
        previous = data.removesuffix(b"KMSG_END\n")
    steps = re.findall(rb"(?m)^\d+,\d+,(\d+),[^;\n]+;frame=([AB]) fb=(\d+) checked=1$", previous)
    restore = re.findall(rb"(?m)^\d+,\d+,(\d+),[^;\n]+;restored=1 fb=(\d+)$", previous)
    if [s[1] for s in steps] != [b"A", b"B"] * 2 or len(restore) != 1:
        raise ValueError("missing frame or restore")
    ids = [s[2] for s in steps]
    if ids[:2] != ids[2:] or len(set(ids + [restore[0][1]])) != 3:
        raise ValueError("unexpected framebuffer reuse")
    times = [int(s[0]) for s in steps + restore]
    if any(b - a < 4900000 for a, b in zip(times, times[1:])):
        raise ValueError("insufficient dwell time")
    print("PASS KMS A/B/A/B and restore, kernel records 0 through", last)


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
