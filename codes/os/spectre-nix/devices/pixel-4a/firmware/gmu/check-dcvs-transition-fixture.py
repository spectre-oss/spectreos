#!/usr/bin/env python3
"""Check register-path DCVS bank readouts against the startup HFI perf table."""

from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
fixture = (HERE / "pixel-hfi-vote-fixture.h").read_text()
match = re.search(r"pixel_perf_words\[43\]\s*=\s*\{(.*?)\};", fixture, re.S)
if not match:
    raise SystemExit("missing performance table fixture")
words = [int(value, 16) for value in re.findall(r"0x[0-9a-fA-F]+", match[1])]
if len(words) != 43 or words[1] != 8:
    raise SystemExit("unexpected performance table shape")

seen = set()
changed = False
lines = (HERE / "dcvs-tcs-transitions.log").read_text().splitlines()
for line in lines:
    request = re.search(r"freq=(\d+) bw=(\d+) ret=(-?\d+)", line)
    states = re.search(r"before=([0-9a-f/]+) after=([0-9a-f/]+)", line)
    if not request or not states:
        raise SystemExit("malformed DCVS capture line")
    freq, bw, result = map(int, request.groups())
    before = [int(part, 16) for part in states[1].split("/")]
    after = [int(part, 16) for part in states[2].split("/")]
    if len(before) != 6 or len(after) != 6 or not 1 <= freq < words[1]:
        raise SystemExit("unexpected DCVS capture shape")
    vote = words[3 + 2 * freq]
    expected_gfx, expected_mx = vote & 0xff, (vote >> 8) & 0xff
    if (bw, result, after[2], after[4], after[3], after[5]) != (
            255, 0, 0x30050, 0x30010, expected_gfx, expected_mx):
        raise SystemExit(f"frequency {freq}: bank readout disagrees with HFI vote")
    if before[0:3:1] != after[0:3:1] or before[4] != after[4]:
        raise SystemExit("bank status, mask, or ARC addresses changed")
    seen.add(freq)
    changed |= before[3] != after[3] or before[5] != after[5]

if len(lines) < 10 or len(seen) < 5 or not changed:
    raise SystemExit("DCVS capture lacks varied physical transitions")
print(f"{len(lines)} physical requests match HFI ARC votes at {len(seen)} frequency indices")
