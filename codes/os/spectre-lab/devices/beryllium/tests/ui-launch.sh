#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Launch the interactive SpectreOS Lab UI (BERYLLIUM-UI-01) live in RAM on Poco F1.
set -euo pipefail
cd "$(dirname "$0")"
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
priv="$out/private"
ui_dir="$out/ui"
img="$ui_dir/ui-boot.img"
serial=$(cat "$priv/serial")

(cd "$ui_dir" && sha256sum --quiet -c SHA256SUMS)

# Wake from parked display-OFF session (or exit an existing UI session) into Fastboot.
devs=$(timeout 5 fastboot devices || true)
if ! echo "$devs" | grep -q "^${serial}[[:space:]]\+fastboot"; then
    python3 -B screen-control.py fastboot
    devs=$(timeout 5 fastboot devices)
fi
echo "$devs" | grep -q "^${serial}[[:space:]]\+fastboot" || { echo "Unexpected fastboot devices: $devs" >&2; exit 1; }
[[ $(echo "$devs" | wc -l) -eq 1 ]] || { echo "Multiple fastboot devices: $devs" >&2; exit 1; }

# RAM-only boot (NEVER flash!)
timeout 30 fastboot -s "$serial" boot "$img"

# Wait for BERYLLIUM-UI-01 CDC-ACM and verify live KMS + touch telemetry.
python3 - <<'PY'
import os
from pathlib import Path
import select
import sys
import time
import tty

def find_ui(deadline):
    while time.monotonic() < deadline:
        for p in sorted(Path("/sys/class/tty").glob("ttyACM*")):
            for parent in p.resolve().parents:
                ser = parent / "serial"
                if ser.is_file():
                    if ser.read_text(errors="ignore").strip() == "BERYLLIUM-UI-01":
                        dev = Path("/dev") / p.name
                        if dev.exists() and os.access(str(dev), os.R_OK | os.W_OK):
                            return dev
                    break
        time.sleep(0.15)
    raise SystemExit("Timed out waiting for BERYLLIUM-UI-01 /dev/ttyACM*")

dev = find_ui(time.monotonic() + 30.0)
print(f"UI_CONNECTED {dev}", flush=True)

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
    tty.setraw(fd)
    # Wait briefly in case ui-present just booted and opened ttyGS0.
    line = ""
    for _ in range(15):
        os.write(fd, b"STATUS\n")
        deadline = time.monotonic() + 1.0
        buf = b""
        while time.monotonic() < deadline:
            r, _, _ = select.select([fd], [], [], max(0.0, deadline - time.monotonic()))
            if not r:
                continue
            chunk = os.read(fd, 512)
            if chunk:
                buf += chunk
                if b"LAB_TOUCH" in buf and b"\n" in buf:
                    break
        for ln in buf.decode("utf-8", errors="replace").splitlines():
            if ln.startswith("LAB_TOUCH "):
                line = ln
                break
        if line:
            break
        time.sleep(0.25)
finally:
    os.close(fd)

if not line:
    raise SystemExit("ERROR: did not receive LAB_TOUCH status from BERYLLIUM-UI-01")
print(line, flush=True)
for req in ("display=kms", "input=nt36672a-ts", "key=1", "off=0", "crtc=1"):
    if req not in line:
        raise SystemExit(f"ERROR: expected {req!r} in {line!r}")
print("UI_LIVE_OK serial=BERYLLIUM-UI-01", flush=True)
PY
