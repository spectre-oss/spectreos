#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Control the RAM-only Beryllium display-OFF parking session."""
import argparse
import os
from pathlib import Path
import select
import subprocess
import sys
import time
import tty

HERE = Path(__file__).resolve().parent
LAB_OUT = HERE.parents[5] / "dist/os/spectre-lab/beryllium"
PRIVATE = LAB_OUT / "private"
SCREEN_DIR = LAB_OUT / "screen"
SCREEN_IMG = SCREEN_DIR / "screen-boot.img"
EXPECTED_VID = "1d6b"
EXPECTED_PID = "0104"
EXPECTED_SERIAL = "BERYLLIUM-SCREEN-01"
UI_SERIAL = "BERYLLIUM-UI-01"


def recorded_serial() -> str:
    return (PRIVATE / "serial").read_text().strip()


def fastboot_rows() -> list[list[str]]:
    out = subprocess.check_output(["fastboot", "devices"], text=True, timeout=5)
    return [line.split() for line in out.splitlines() if line.strip()]


def fastboot_ready(serial: str) -> bool:
    rows = fastboot_rows()
    if not rows:
        return False
    if len(rows) != 1 or rows[0][0] != serial or rows[0][1] != "fastboot":
        raise RuntimeError(f"Unexpected Fastboot device list: {rows}")
    return True


def find_acm_by_serial(target_serial: str, wait_s: float) -> tuple[str, Path]:
    deadline = time.monotonic() + wait_s
    while True:
        matches: list[tuple[str, Path]] = []
        for tty_sys in sorted(Path("/sys/class/tty").glob("ttyACM*")):
            for parent in tty_sys.resolve().parents:
                ser_file = parent / "serial"
                if ser_file.is_file():
                    try:
                        vid = (parent / "idVendor").read_text().strip().lower()
                        pid = (parent / "idProduct").read_text().strip().lower()
                        ser = ser_file.read_text(errors="ignore").strip()
                    except OSError:
                        break
                    if (vid, pid, ser) == (EXPECTED_VID, EXPECTED_PID, target_serial):
                        dev = Path("/dev") / tty_sys.name
                        if dev.exists() and os.access(str(dev), os.R_OK | os.W_OK):
                            matches.append((parent.name, dev))
                    break
        if len(matches) == 1:
            return matches[0]
        if len(matches) > 1:
            raise RuntimeError(f"Multiple {target_serial} devices found: {matches}")
        if time.monotonic() >= deadline:
            raise RuntimeError(f"Timed out waiting for {target_serial} USB ACM port")
        time.sleep(0.15)


def find_screen_port(wait_s: float) -> tuple[str, Path]:
    return find_acm_by_serial(EXPECTED_SERIAL, wait_s)


def open_tty_with_retry(dev: Path, wait_s: float = 5.0) -> int:
    deadline = time.monotonic() + wait_s
    while True:
        try:
            return os.open(str(dev), os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        except PermissionError:
            if time.monotonic() >= deadline:
                raise
            time.sleep(0.05)


def exchange(fd: int, action: str, timeout_s: float = 3.0, prefix: str = "BERYLLIUM-SCREEN") -> str:
    tty.setraw(fd)
    packet = (action + "\n").encode("ascii")
    if os.write(fd, packet) != len(packet):
        raise OSError("short command write")
    deadline = time.monotonic() + timeout_s
    buf = b""
    while len(buf) < 128 and time.monotonic() < deadline:
        rem = max(0.0, deadline - time.monotonic())
        if select.select([fd], [], [], rem)[0]:
            chunk = os.read(fd, 64)
            if not chunk:
                raise OSError("USB disconnected")
            buf += chunk
            if b"\n" in buf:
                break
    allowed = ("OFF", "ON") if action == "STATUS" else (action,)
    for state in allowed:
        if buf == f"{prefix} {state}\n".encode("ascii"):
            return state
    raise RuntimeError(f"Unexpected reply to {action}: {buf!r}")


def send_command(action: str, wait_s: float = 5.0) -> str:
    port_name, dev = find_screen_port(wait_s)
    fd = open_tty_with_retry(dev)
    try:
        reply = exchange(fd, action)
    finally:
        os.close(fd)
    if PRIVATE.is_dir():
        (PRIVATE / "screen-port").write_text(port_name + "\n")
    return reply


def send_ui_fastboot(wait_s: float = 5.0) -> str:
    _port_name, dev = find_acm_by_serial(UI_SERIAL, wait_s)
    fd = open_tty_with_retry(dev)
    try:
        return exchange(fd, "FASTBOOT", prefix="BERYLLIUM-UI")
    finally:
        os.close(fd)


def cmd_status(wait_s: float) -> int:
    reply = send_command("STATUS", wait_s=wait_s)
    print(reply, flush=True)
    return 0 if reply == "OFF" else 1


def cmd_off(wait_s: float) -> int:
    if send_command("OFF", wait_s=wait_s) != "OFF":
        raise RuntimeError("Missing OFF acknowledgement")
    if send_command("STATUS", wait_s=wait_s) != "OFF":
        raise RuntimeError("Display did not read back as OFF")
    print("OFF", flush=True)
    return 0


def cmd_fastboot(wait_s: float) -> int:
    serial = recorded_serial()
    if fastboot_ready(serial):
        print(f"FASTBOOT_READY serial={serial}", flush=True)
        return 0
    ui_present = False
    try:
        find_acm_by_serial(UI_SERIAL, wait_s=0.4)
        ui_present = True
    except RuntimeError:
        ui_present = False
    if ui_present:
        if send_ui_fastboot(wait_s=5.0) != "FASTBOOT":
            raise RuntimeError("Missing BERYLLIUM-UI FASTBOOT exit acknowledgement")
    elif send_command("FASTBOOT", wait_s=min(wait_s, 10.0)) != "FASTBOOT":
        raise RuntimeError("Missing FASTBOOT exit acknowledgement")
    deadline = time.monotonic() + wait_s
    while time.monotonic() < deadline:
        if fastboot_ready(serial):
            print(f"FASTBOOT_READY serial={serial}", flush=True)
            return 0
        time.sleep(0.25)
    raise RuntimeError(f"Timed out waiting for Fastboot serial {serial}")


def cmd_park(wait_s: float) -> int:
    serial = recorded_serial()
    already_parked = False
    try:
        find_screen_port(wait_s=0.5)
        already_parked = True
    except RuntimeError:
        already_parked = False

    if already_parked:
        if send_command("OFF", wait_s=5.0) != "OFF":
            raise RuntimeError("Missing OFF acknowledgement on existing session")
    else:
        if not fastboot_ready(serial):
            raise RuntimeError(f"Device {serial} is neither parked nor in Fastboot")
        if not SCREEN_IMG.is_file():
            raise RuntimeError(f"Missing screen-off image: {SCREEN_IMG}")
        subprocess.run(["sha256sum", "--quiet", "-c", "SHA256SUMS"],
                       cwd=SCREEN_DIR, check=True)
        # RAM-only boot (NEVER flash!)
        subprocess.run(["timeout", "30", "fastboot", "-s", serial, "boot", str(SCREEN_IMG)],
                       check=True)
        if send_command("OFF", wait_s=wait_s) != "OFF":
            raise RuntimeError("Missing OFF acknowledgement after booting screen-park image")

    if send_command("STATUS", wait_s=5.0) != "OFF":
        raise RuntimeError("Display did not read back as OFF")
    print(f"PARK_OK display=OFF serial={EXPECTED_SERIAL}", flush=True)
    return 0


def cmd_state() -> int:
    try:
        find_acm_by_serial(UI_SERIAL, wait_s=0.4)
        print("ui", flush=True)
        return 0
    except (RuntimeError, OSError):
        pass
    try:
        reply = send_command("STATUS", wait_s=0.5)
        print("parked" if reply == "OFF" else "unknown", flush=True)
        return 0 if reply == "OFF" else 1
    except (RuntimeError, OSError):
        pass
    try:
        serial = recorded_serial()
        if fastboot_ready(serial):
            print("fastboot", flush=True)
            return 0
    except (RuntimeError, OSError, subprocess.SubprocessError):
        pass
    print("unknown", flush=True)
    return 1


def main() -> int:
    parser = argparse.ArgumentParser(description="Beryllium display-OFF park controller")
    parser.add_argument("action", choices=("status", "off", "fastboot", "park", "state"))
    parser.add_argument("--wait", type=float, default=30.0)
    args = parser.parse_args()
    try:
        if args.action == "status":
            return cmd_status(min(args.wait, 10.0) if args.wait == 30.0 else args.wait)
        if args.action == "off":
            return cmd_off(min(args.wait, 10.0) if args.wait == 30.0 else args.wait)
        if args.action == "fastboot":
            return cmd_fastboot(args.wait)
        if args.action == "park":
            return cmd_park(args.wait)
        return cmd_state()
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        print(f"SCREEN_CONTROL_ERROR: {exc}", file=sys.stderr, flush=True)
        return 1


if __name__ == "__main__":
    sys.exit(main())
