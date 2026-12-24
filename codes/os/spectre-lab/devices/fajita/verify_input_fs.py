# SPDX-License-Identifier: GPL-3.0-only
"""Validate a full-speed interactive capture independently of user actions."""
from pathlib import Path
import re
from verify_link import require, verify


def missing_events(stats):
    missing = []
    for field, names in (
        ("profiles", ("silent", "vibrate", "ring")),
        ("lids", ("cover open", "cover closed")),
        ("presses", ("volume up press", "volume down press", "power press")),
        ("ups", ("volume up release", "volume down release", "power release")),
    ):
        mask = int(stats[field])
        require(0 <= mask < 1 << len(names), f"invalid {field} mask")
        missing.extend(name for bit, name in enumerate(names) if not mask & (1 << bit))
    if not (int(stats["touches"]) > 0 and int(stats["moves"]) > 0
            and stats["touches"] == stats["releases"]):
        missing.append("balanced touch contacts with movement")
    return missing


def check(folder):
    verify(folder, False)
    links = [row.rsplit(" ", 8) for row in (folder / "host").read_text().splitlines()
             if " configured " in row and " 1d6b 0104 " in row]
    require(links and all(row[6] == "12" for row in links), "expected USB full speed")
    data = max(folder.glob("snapshot-*.kmsg")).read_bytes()
    require(b";input-lab devices=31\n" in data, "missing evdev device")
    require(b";restored=1 fb=" in data, "original CRTC not restored")
    result = re.findall(rb";input-lab (touches=.+)\n", data)
    require(len(result) == 1, "missing or duplicate input result")
    stats = dict(pair.split("=") for pair in result[0].decode().split())
    require(stats["drops"] == stats["failed"] == "0" and int(stats["commits"]) >= 28,
            "input or display failure")
    require(len(stats) == len(result[0].split()) and all(v.isdecimal() for v in stats.values()),
            "duplicate or invalid counter")
    print(result[0].decode())
    missing = missing_events(stats)
    print("Missing events: " + ", ".join(missing) if missing else "All input event masks covered")
    return missing


if __name__ == "__main__":
    import argparse
    import sys
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--require-all", action="store_true")
    args = parser.parse_args()
    if check(args.folder) and args.require_all:
        sys.exit(1)
