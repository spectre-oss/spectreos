#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Verify complete Fajita USB exports against device digests and a known fixture."""
import hashlib
from pathlib import Path
from verify_link import require, verify
from verify_uboot import check

FIXTURE = hashlib.shake_256(b"Fajita Lab USB v1").hexdigest(2048).encode() + b"\n"


def describe(data):
    return f"{len(data)} {hashlib.sha256(data).hexdigest()}".encode()


def pair(report, log):
    require(report.endswith(b"FAJITA_LAB_END\n"), "truncated report")
    header, data = report.rsplit(b"\npayload=", 1)
    payload, message, body = data.split(b"\n", 2)
    require(b"lab_stage=uboot-early-f8c04469" in header.splitlines(), "missing runtime marker")
    require(body == FIXTURE + b"FAJITA_LAB_END\n", "unexpected payload bytes")
    require(payload == describe(FIXTURE), "payload size or digest mismatch")
    require(message == b"log=" + describe(log), "kernel log size or digest mismatch")


def audit(folder, reconnect, expected_speed="12"):
    check(folder)
    verify(folder, reconnect)
    logs = sorted(folder.glob("snapshot-*.kmsg"))
    require(len(logs) >= 32, "fewer than 32 complete transfers")
    for log in logs:
        name = log.stem.replace("snapshot-", "manifest-") + ".txt"
        pair((folder / name).read_bytes(), log.read_bytes())
    speeds = set()
    for line in (folder / "host").read_text().splitlines()[1:]:
        _, state, _, _, vid, pid, speed, _, _ = line.rsplit(" ", 8)
        if state == "configured" and (vid, pid) == ("1d6b", "0104"):
            speeds.add(speed)
    require(speeds == {expected_speed}, f"unexpected USB speeds {speeds}")
    print("Negotiated Mbps", expected_speed)
    print("PASS", len(logs), "matched payload and kernel log pairs, final log",
          describe(logs[-1].read_bytes()).decode())


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--reconnect", action="store_true")
    parser.add_argument("--high-speed", action="store_true")
    args = parser.parse_args()
    audit(args.folder, args.reconnect, "480" if args.high_speed else "12")
