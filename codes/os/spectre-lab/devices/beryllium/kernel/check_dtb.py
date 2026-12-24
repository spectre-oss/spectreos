#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Verify compiled Beryllium Lab DTB using dtc decompilation (no pylibfdt required)."""
from pathlib import Path
import re
import subprocess
import sys


def node_block(dts: str, pattern: str) -> str:
    m = re.search(pattern, dts, re.MULTILINE)
    if not m:
        raise SystemExit(f"Missing DT node matching {pattern}")
    start = dts.index("{", m.start())
    depth = 0
    for i in range(start, len(dts)):
        if dts[i] == "{":
            depth += 1
        elif dts[i] == "}":
            depth -= 1
            if depth == 0:
                return dts[start:i + 1]
    raise SystemExit(f"Unterminated block for {pattern}")


def main():
    args = sys.argv[1:]
    allow_slpi = False
    if args and args[0] == "--allow-slpi":
        allow_slpi = True
        args = args[1:]
    if len(args) != 2:
        raise SystemExit("usage: check_dtb.py [--allow-slpi] <dtc> <dtb>")
    dtc, dtb = args[0], args[1]
    dts = subprocess.check_output([dtc, "-I", "dtb", "-O", "dts", dtb], text=True)

    # Confirm board identity.
    if 'compatible = "xiaomi,beryllium-tianma"' not in dts:
        raise SystemExit("Missing xiaomi,beryllium-tianma compatible")

    # Confirm internal storage and unverified remoteproc/video engines are disabled.
    must_disable = [
        r"\bufshc@1d84000\b",
        r"\bphy@1d87000\b",
        r"\bmmc@8804000\b",
        r"\bremoteproc-adsp\b",
        r"\bremoteproc-cdsp\b",
        r"\bremoteproc@4080000\b",   # mss_pil
        r"\bipa@1e40000\b",
        r"\bvideo-codec@aa00000\b",
    ]
    if not allow_slpi:
        must_disable.append(r"\bremoteproc@5c00000\b")   # slpi_pas
    for pat in must_disable:
        blk = node_block(dts, pat)
        if 'status = "disabled";' not in blk:
            raise SystemExit(f"Node {pat} is not disabled in Lab DTB")

    if allow_slpi:
        slpi = node_block(dts, r"\bremoteproc@5c00000\b")
        if 'status = "okay";' not in slpi:
            raise SystemExit("Node remoteproc@5c00000 (slpi_pas) is not enabled in --allow-slpi DTB")

    # Confirm display panel, WLED backlight, and USB DWC3 gadget LPM guard.
    panel = node_block(dts, r"\bpanel@0\b")
    if 'novatek,nt36672a' not in panel or 'status = "okay";' not in panel:
        raise SystemExit("Tianma Novatek NT36672A panel not enabled")
    usb = node_block(dts, r"\busb@a600000\b")
    if "snps,usb2-gadget-lpm-disable;" not in usb:
        raise SystemExit("Missing snps,usb2-gadget-lpm-disable on usb@a600000")

    label = " (--allow-slpi)" if allow_slpi else ""
    print(f"PASS Beryllium Lab DTB{label} ({Path(dtb).stat().st_size} bytes)")


if __name__ == "__main__":
    main()
