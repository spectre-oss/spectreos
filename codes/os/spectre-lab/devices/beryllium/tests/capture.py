#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Capture and verify Beryllium Lab CDC-ACM output and 64 KiB SHA-256 payload."""
import hashlib
import os
from pathlib import Path
import select
import sys
import termios
import time


def expected_payload_sha256() -> str:
    state = 0x53504631
    h = hashlib.sha256()
    buf = bytearray(65536)
    for i in range(65536):
        state = (state * 1664525 + 1013904223) & 0xFFFFFFFF
        buf[i] = (state >> 24) & 0xFF
    h.update(buf)
    return h.hexdigest()


def find_acm(deadline: float) -> Path:
    while time.monotonic() < deadline:
        for p in sorted(Path("/sys/class/tty").glob("ttyACM*")):
            serial_paths = list(p.resolve().parents)
            for parent in serial_paths:
                ser = parent / "serial"
                if ser.is_file():
                    if ser.read_text(errors="ignore").strip() == "BERYLLIUM-LAB-01":
                        dev = Path("/dev") / p.name
                        if dev.exists() and os.access(str(dev), os.R_OK | os.W_OK):
                            return dev
                    break
        time.sleep(0.1)
    raise SystemExit("Timed out waiting for BERYLLIUM-LAB-01 /dev/ttyACM*")


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: capture.py <out-file>")
    out_path = Path(sys.argv[1])
    dev = find_acm(time.monotonic() + 30.0)
    print(f"ACM_CONNECTED {dev}", flush=True)

    open_deadline = time.monotonic() + 5.0
    fd = None
    while fd is None:
        try:
            fd = os.open(str(dev), os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        except PermissionError:
            if time.monotonic() >= open_deadline:
                raise
            time.sleep(0.05)
    try:
        attrs = termios.tcgetattr(fd)
        attrs[0] = 0
        attrs[1] = 0
        attrs[2] = (attrs[2] & ~(termios.CSIZE | termios.PARENB)) | termios.CS8 | termios.CREAD | termios.CLOCAL
        attrs[3] = 0
        termios.tcsetattr(fd, termios.TCSANOW, attrs)
        os.write(fd, b"G")

        chunks = []
        deadline = time.monotonic() + 32.0
        while time.monotonic() < deadline:
            r, _, _ = select.select([fd], [], [], 0.5)
            if not r:
                if b"SPECTRE_BERYLLIUM_LAB_END" in b"".join(chunks):
                    break
                continue
            try:
                data = os.read(fd, 8192)
            except OSError:
                break
            if not data:
                break
            chunks.append(data)
            if b"SPECTRE_BERYLLIUM_LAB_END" in b"".join(chunks[-4:]):
                break
    finally:
        os.close(fd)

    raw = b"".join(chunks)
    out_path.write_bytes(raw)
    text = raw.decode("utf-8", errors="replace")

    if "SPECTRE_BERYLLIUM_LAB_BEGIN" not in text or "SPECTRE_BERYLLIUM_LAB_END" not in text:
        raise SystemExit(f"Incomplete Lab frame ({len(raw)} bytes)")

    # Verify 64 KiB payload digest
    p_start = text.index("PAYLOAD_BEGIN raw_bytes=65536\n") + len("PAYLOAD_BEGIN raw_bytes=65536\n")
    p_end = text.index("PAYLOAD_END\n", p_start)
    hex_lines = [ln.strip() for ln in text[p_start:p_end].splitlines() if ln.strip()]
    payload_bytes = bytes.fromhex("".join(hex_lines))
    got_sha = hashlib.sha256(payload_bytes).hexdigest()
    exp_sha = expected_payload_sha256()
    if len(payload_bytes) != 65536 or got_sha != exp_sha:
        raise SystemExit(f"Payload mismatch: len={len(payload_bytes)} got={got_sha} exp={exp_sha}")

    if "storage_isolated=yes count=0" not in text:
        raise SystemExit("Storage isolation check failed!")

    print(f"CAPTURE_OK bytes={len(raw)} payload_sha256={got_sha}", flush=True)
    for line in text.splitlines():
        if line.startswith(("uname=", "kernel_tainted=", "dt_model=", "meminfo=",
                            "storage_isolated=", "rtc_epoch=", "s2idle",
                            "drm_", "kms_", "wled_step=", "dpms_", "backlight",
                            "input_cap=", "acm_setup_rc=", "cpufreq_", "thermal_zone_count=",
                            "thermal_sample=", "hwrng_ok=", "crypto_", "zram_", "watchdog0_",
                            "iio", "power_", "leds=", "bluetooth=", "tee", "soc",
                            "ath10k_drv=", "camss_drv=", "venus_drv=", "sound=", "cam_", "fw_")):
            print("  " + line, flush=True)


if __name__ == "__main__":
    main()
