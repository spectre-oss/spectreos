#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Receive a single Sunfish diagnostic report without sending serial data."""

import argparse
import os
from pathlib import Path
import re
import select
import sys
import termios
import time
import tty

IDENTITY = {"idVendor": "18d1", "idProduct": "4ee7",
            "product": "Sunfish display probe", "serial": "displayprobe"}
BEGIN = b"SUNFISH_DISPLAY_BEGIN"
END = b"SUNFISH_DISPLAY_END"
LIMIT = 16384


def socket_ports(port, root=Path("/sys/bus/usb/devices")):
    """Include a root hub's USB2/USB3 companion only for reciprocal peers."""
    ports = {port}
    match = re.fullmatch(r"([0-9]+)-([0-9]+)", port)
    if not match:
        return ports
    bus, number = match.groups()
    local = root / f"{bus}-0:1.0" / f"usb{bus}-port{number}"
    try:
        peer = (local / "peer").resolve(strict=True)
        name = re.fullmatch(r"usb([0-9]+)-port([0-9]+)", peer.name)
        if name and (peer / "peer").samefile(local):
            other, index = name.groups()
            if (root / f"{other}-0:1.0" / peer.name).samefile(peer):
                ports.add(f"{other}-{index}")
    except (OSError, RuntimeError):
        pass
    return ports


def matches(node, port):
    try:
        interface = (node / "device").resolve(strict=True)
        # Interface 02 on the dual ACM image belongs to the SSH byte stream.
        number = interface / "bInterfaceNumber"
        if number.exists() and number.read_text().strip() != "00":
            return False
        for parent in interface.parents:
            if (parent / "idVendor").exists():
                return parent.name == port and all(
                    (parent / key).read_text().strip() == value
                    for key, value in IDENTITY.items())
    except (OSError, UnicodeError):
        pass
    return False


def receive(fd, deadline):
    data = bytearray()
    while len(data) < LIMIT:
        left = deadline - time.monotonic()
        if left <= 0 or not select.select([fd], [], [], left)[0]:
            raise TimeoutError("display report timed out")
        chunk = os.read(fd, min(1024, LIMIT - len(data)))
        if not chunk:
            raise ValueError("display probe disconnected before end marker")
        data.extend(chunk)
        lines = bytes(data).replace(b"\r\n", b"\n").split(b"\n")
        if END not in lines[:-1]:
            continue
        if (lines[0] != BEGIN or lines[-2:] != [END, b''] or
                lines.count(BEGIN) != 1 or lines.count(END) != 1 or
                len(lines) < 5 or not re.fullmatch(rb"[0-9][\w.+-]*", lines[1]) or
                not all(re.fullmatch(rb"[\t -~]{0,512}", line) for line in lines)):
            raise ValueError("invalid display report")
        return b"\n".join(lines).decode("ascii")
    raise ValueError("display report too large")


def port_state(device):
    """Describe the link without exposing arbitrary device strings or serials."""
    if not device.is_dir():
        return "disconnected"
    try:
        info = {key: (device / key).read_text().strip() for key in ("idVendor", "idProduct")}
        if (info["idVendor"], info["idProduct"]) != ("18d1", "4ee7"):
            return "other USB identity"
        for key in ("product", "serial"):
            info[key] = (device / key).read_text().strip()
    except (OSError, UnicodeError):
        return "USB descriptors unavailable"
    if info == IDENTITY:
        return "Linux display gadget"
    if info["serial"] == "sunfish-lab":
        markers = {"Sunfish before Linux": "before sunfish_ram",
                   "Sunfish command returned": "sunfish_ram returned",
                   "Sunfish USB heartbeat": "control heartbeat"}
        if info["product"] in markers:
            return markers[info["product"]]
    return "USB 18d1:4ee7 without recognized marker"


def checked_ports(port):
    if not re.fullmatch(r"[0-9]+-[0-9]+(?:\.[0-9]+)*", port):
        raise ValueError("invalid USB topology name")
    return sorted(socket_ports(port))


def watch_transfer(port):
    """Observe descriptors only until the runner closes the control pipe."""
    ports = checked_ports(port)
    start = time.monotonic()
    previous = {}
    ready = False
    while True:
        for p in ports:
            state = port_state(Path("/sys/bus/usb/devices") / p)
            if previous.get(p) != state:
                print(f"Transfer +{time.monotonic() - start:.1f}s {p} {state}",
                      file=sys.stderr, flush=True)
                previous[p] = state
        if not ready:
            print("READY", flush=True)
            ready = True
        if select.select([sys.stdin], [], [], 0.1)[0]:
            return


def capture(port):
    ports = checked_ports(port)
    start = time.monotonic()
    deadline = start + 60
    previous = {}
    saw_device = False
    saw_display = False
    acm_error = None

    def record(p, state):
        if previous.get(p) != state:
            print(f"USB +{time.monotonic() - start:.1f}s {p} {state}",
                  file=sys.stderr, flush=True)
            previous[p] = state

    while time.monotonic() < deadline:
        states = {p: port_state(Path("/sys/bus/usb/devices") / p) for p in ports}
        saw_device |= any(stage != "disconnected" for stage in states.values())
        saw_display |= "Linux display gadget" in states.values()
        for node in Path("/sys/class/tty").glob("ttyACM*"):
            matched = next((p for p in ports if matches(node, p)), None)
            if matched is None:
                continue
            try:
                fd = os.open("/dev/" + node.name, os.O_RDONLY | os.O_NOCTTY |
                             os.O_NONBLOCK | os.O_NOFOLLOW)
            except (FileNotFoundError, PermissionError) as error:
                # sysfs may appear before udev creates the node and grants access.
                reason = "access denied" if isinstance(error, PermissionError) else "node missing"
                acm_error = f"display gadget ACM {reason}"
                states[matched] = acm_error
                continue
            try:
                dev = os.fstat(fd).st_rdev
                if ((node / "dev").read_text().strip() != f"{os.major(dev)}:{os.minor(dev)}"
                        or not matches(node, matched)):
                    raise ValueError("USB identity changed")
                record(matched, "Linux display gadget ACM opened")
                tty.setraw(fd, termios.TCSANOW)
                return receive(fd, deadline)
            finally:
                os.close(fd)
        for p, state in states.items():
            record(p, state)
        time.sleep(0.1)
    if acm_error:
        raise TimeoutError(acm_error)
    if saw_display:
        raise TimeoutError("display gadget observed without matching ACM interface")
    if saw_device:
        raise TimeoutError("USB observed without a confirmed display gadget")
    raise TimeoutError("no USB device observed on requested socket")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", help="USB topology name from sysfs, e.g. 1-3.2")
    parser.add_argument("--watch-transfer", action="store_true",
                        help="signal readiness then observe USB descriptors until stdin is readable")
    args = parser.parse_args()
    try:
        if args.watch_transfer:
            watch_transfer(args.port)
        else:
            sys.stdout.write(capture(args.port))
    except (OSError, ValueError, termios.error) as error:
        sys.exit(str(error))
