#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Record host USB state changes on one directly connected port. No writes."""
import re
import sys
import time
from pathlib import Path


def read(path):
    try:
        return path.read_text().strip()
    except OSError:
        return "-"


def watch(name):
    bus, number = re.fullmatch(r"(\d+)-(\d+)", name).groups()
    usb = Path("/sys/bus/usb/devices")
    port = usb / f"usb{bus}/{bus}-0:1.0/usb{bus}-port{number}"
    device = usb / name
    if not (port / "state").exists():
        raise SystemExit("host port state unavailable")
    last = None
    start = time.monotonic()
    print("seconds state overcurrent devnum vid pid speed runtime control", flush=True)
    while time.monotonic() - start < 105:
        state = (read(port / "state"), read(port / "over_current_count"),
                 *(read(device / f) for f in ("devnum", "idVendor", "idProduct",
                                               "speed", "power/runtime_status", "power/control")))
        if state != last:
            print(f"{time.monotonic() - start:.3f}", *state, flush=True)
            last = state
        time.sleep(.025)


if __name__ == "__main__":
    watch(sys.argv[1])
