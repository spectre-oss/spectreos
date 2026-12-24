#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Validate a completed, private capture. Serial identity is checked by the launcher."""
import argparse
from pathlib import Path
import re
from frames import coverage


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def verify(folder, reconnect, suspend=False):
    events = (folder / "events").read_text().splitlines()
    require(events[-1].endswith(" 18d1:d00d"), "missing Fastboot return")
    reports = [float(s.split()[1]) for s in events if s.startswith("report ")]
    require(len(reports) >= 2, "insufficient inventory frames")
    info = (folder / "report").read_text().splitlines()
    require(info[0] == "FAJITA_LAB_BEGIN" and info[-1] == "FAJITA_LAB_END"
            and {"model=OnePlus 6T", "storage=disabled", "kernel=7.4.0-rc4-fajita-lab"}
            <= set(info), "bad inventory")
    ports = {}
    for row in (folder / "host").read_text().splitlines()[1:]:
        time, state, over, number, vid, pid, speed, runtime, control = row.rsplit(" ", 8)
        if vid == "1d6b" and pid == "0104" and state == "configured":
            ports.setdefault(number, float(time))
    require(len(ports) == 1 + int(reconnect or suspend), "unexpected number of configured USB devices")
    require(events.count("ACM open") >= len(ports), "missing ACM reopen")
    previous = b""
    snapshots = sorted(folder.glob("snapshot-*.kmsg"))
    require(len(snapshots) >= 2, "too few snapshots")
    before = after = 0
    for path in snapshots:
        data = path.read_bytes()
        first, last, gaps = coverage(data)
        require(first == 0 and not gaps and data.startswith(previous)
                and data.endswith(b"KMSG_END\n"), "broken ring continuity")
        previous = data.removesuffix(b"KMSG_END\n")
        if b";fajita-lab test disconnect\n" not in data:
            before += 1
        if b";fajita-lab test rebound\n" in data:
            after += 1
    if reconnect:
        require(before and after, "missing snapshots across test rebind")
        second = list(ports.values())[1]
        require(reports[0] < second < reports[-1], "reports do not span rebind")
        require(previous.count(b";fajita-lab test disconnect\n") == 1 and
                previous.count(b";fajita-lab test rebound\n") == 1, "unexpected rebind count")
    else:
        require(not after and b";fajita-lab test disconnect\n" not in previous,
                "unexpected test marker")
    if suspend:
        second = list(ports.values())[1]
        require(reports[0] < second < reports[-1], "reports do not span suspend")
        require(b"PM: suspend entry" not in snapshots[0].read_bytes(), "missing baseline")
        markers = (b";power-lab blank=1", b";power-lab alarm-armed=1",
                   b";PM: suspend entry (s2idle)", b";PM: suspend exit",
                   b";power-lab freeze=6 errno=0 suspended-ms=",
                   b";power-lab alarm-fired=1", b";power-lab wake=1", b";restored=1 fb=")
        cursor = 0
        for marker in markers:
            require(previous.count(marker) == 1 and marker in previous[cursor:],
                    f"missing, repeated or out of order: {marker!r}")
            cursor = previous.index(marker, cursor) + len(marker)
        duration = int(re.search(rb"suspended-ms=(\d+)", previous)[1])
        require(2500 <= duration <= 5500, "unexpected sleep duration")
        print("suspended milliseconds", duration)
    require(b"was not queued to ep1in" not in previous, "DWC3 endpoint teardown error")
    beats = re.findall(rb"^\d+,\d+,(\d+),[^;]*;fajita-lab USB state=", previous, re.M)
    require(beats and int(beats[-1]) >= 33000000, "capture ended before 33s device uptime")
    print(folder.name, len(ports), "links,", len(snapshots), "snapshots, records 0 through", last)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--reconnect", action="store_true")
    mode.add_argument("--suspend", action="store_true")
    args = parser.parse_args()
    verify(args.folder, args.reconnect, args.suspend)
