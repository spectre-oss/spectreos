#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Capture complete frames across USB re-enumeration without writing to ACM."""
import os
from pathlib import Path
import select
import sys
import time
import tty
from frames import decode, coverage

port = Path("/sys/bus/usb/devices") / sys.argv[1]
folder = Path(sys.argv[2])
start = time.monotonic()
last = None
buf = bytearray()
fd = None
count = 0
pending = None
while time.monotonic() - start < 100:
    try:
        number = (port / "devnum").read_text().strip()
        ident = (port / "idVendor").read_text().strip() + ":" + (port / "idProduct").read_text().strip()
    except OSError:
        number, ident = None, "absent"
    if last != (number, ident):
        print(round(time.monotonic() - start, 2), ident, flush=True)
        if fd is not None:
            os.close(fd)
            fd = None
        pending = None
        buf.clear()
        last = (number, ident)
        if ident == "18d1:d00d" and time.monotonic() - start > 6:
            break
    if ident != "1d6b:0104":
        time.sleep(.15)
        continue
    try:
        if fd is None:
            if (port / "serial").read_text().strip() != "FAJITA-LAB-01":
                raise SystemExit("unexpected serial gadget")
            paths = [p for p in Path("/sys/class/tty").glob("ttyACM*")
                     if port.resolve() in p.resolve().parents]
            if len(paths) != 1:
                time.sleep(.1)
                continue
            fd = os.open("/dev/" + paths[0].name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOCTTY)
            tty.setraw(fd)
            print("ACM open", flush=True)
        if select.select([fd], [], [], .25)[0]:
            data = os.read(fd, 65536)
            if data:
                buf.extend(data)
                if b"_END" not in buf:
                    if len(buf) > 10 * 1024 * 1024:
                        raise SystemExit("oversized capture")
                    continue
                frames, buf = decode(buf)
                for tag, frame in frames:
                    if tag == b"FAJITA_LAB":
                        pending = frame
                        if not (folder / "report").exists():
                            (folder / "report").write_bytes(frame)
                        print("report", round(time.monotonic() - start, 2), flush=True)
                    else:
                        count += 1
                        if pending is not None and b"\npayload=" in pending:
                            (folder / f"manifest-{count:03}.txt").write_bytes(pending)
                        pending = None
                        (folder / f"snapshot-{count:03}.kmsg").write_bytes(frame)
                        print("snapshot", count, *coverage(frame), flush=True)
            else:
                os.close(fd)
                fd = None
                pending = None
                buf.clear()
                time.sleep(.1)
    except OSError as exc:
        pending = None
        buf.clear()
        print("ACM errno", exc.errno, flush=True)
        if fd is not None:
            os.close(fd)
            fd = None
        time.sleep(.5)
