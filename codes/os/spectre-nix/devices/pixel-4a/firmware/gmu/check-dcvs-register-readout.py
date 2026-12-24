#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check the bounded physical AP-to-GMU DCVS register audit."""

from pathlib import Path
import re


lines = (Path(__file__).with_name("dcvs-register-readout.log")
         .read_text().splitlines())
pattern = re.compile(
    r"sunfish-dcvs-reg: idx=(\d+)/(\d+) ack=([0-9a-f]{8}) "
    r"perf=([0-9a-f]{8}) bw=([0-9a-f]{8}) "
    r"return=([0-9a-f]{8}) ret=(-?\d+)"
)
seen = set()
for line in lines:
    match = pattern.search(line)
    if not match:
        raise SystemExit("unexpected audit line")
    freq, bw = map(int, match.group(1, 2))
    ack, perf, packed_bw, returned = (int(value, 16)
                                      for value in match.group(3, 4, 5, 6))
    ret = int(match.group(7))
    if not 1 <= freq <= 7 or (bw, ack, perf, packed_bw, returned, ret) != (
            255, 0, 0x30000000 | freq, 0x000ff0ff, 0, 0):
        raise SystemExit(f"unexpected register/OOB result for index {freq}")
    seen.add(freq)

if len(lines) < 10 or len(seen) < 5:
    raise SystemExit("capture lacks varied physical frequency requests")
print(f"{len(lines)} physical DCVS register requests cover indices {sorted(seen)}")
