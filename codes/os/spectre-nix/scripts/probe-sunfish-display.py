#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Read Sunfish display state without changing brightness or power."""
import json
from pathlib import Path
import platform
import re
import subprocess


def read(path):
    try:
        return path.read_text().rstrip("\0\n")
    except OSError as exc:
        return {"error": exc.strerror}


def link(path):
    try:
        return path.resolve(strict=True).name
    except OSError as exc:
        return {"error": exc.strerror}


def snapshot(sysfs):
    board = read(sysfs / "firmware/devicetree/base/compatible")
    if not isinstance(board, str) or "google,sunfish" not in board.split("\0"):
        raise SystemExit(f"Cannot confirm google,sunfish from live DT ({board!r})")
    result = {"kernel": platform.release(), "board": board.split("\0"),
              "dsi": {}, "connectors": {}, "backlights": {}, "drm_state": {}}
    for dev in sorted((sysfs / "bus/mipi-dsi/devices").glob("*")):
        compat = read(dev / "of_node/compatible")
        result["dsi"][dev.name] = {
            "driver": link(dev / "driver"),
            "compatible": compat.split("\0") if isinstance(compat, str) else compat,
        }
    for dev in sorted((sysfs / "class/drm").glob("card*-DSI-*")):
        result["connectors"][dev.name] = {
            key: read(dev / key) for key in ("status", "enabled", "modes")
        }
        card = dev.name.split("-")[0].removeprefix("card")
        state = read(sysfs / "kernel/debug/dri" / card / "state")
        if isinstance(state, str):
            state = [line.strip() for line in state.splitlines()
                     if line.strip().startswith(("crtc[", "active=", "mode:"))]
        result["drm_state"][card] = state
    for dev in sorted((sysfs / "class/backlight").glob("*")):
        values = {key: read(dev / key) for key in
                  ("type", "brightness", "actual_brightness", "max_brightness", "bl_power")}
        values["parent"] = link(dev / "device")
        result["backlights"][dev.name] = values
    return result


def display_log():
    try:
        log = subprocess.run(["dmesg"], capture_output=True, text=True,
                             errors="replace", timeout=10, check=True)
    except (OSError, subprocess.SubprocessError) as exc:
        return {"error": str(exc)}
    pattern = r"ams581vf01|DCS on failed|keep_rails|backlight|(?:msm|drm).*dsi"
    return [line for line in log.stdout.splitlines() if re.search(pattern, line, re.I)]


if __name__ == "__main__":
    report = snapshot(Path("/sys"))
    report["panel_log"] = display_log()
    print(json.dumps(report, indent=2))
