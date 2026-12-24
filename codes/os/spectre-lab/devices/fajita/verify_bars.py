"""Audit synthetic frame results without exporting pixel data."""
from verify_graph import graph, audit
from pathlib import Path
import sys
import re


def verify(log, sensors=(376,371)):
    graph(log)
    for n, bus in ((376,17),(371,16)):
        if n not in sensors:
            continue
        w,h,pitch = (2592,1940,3248) if n==376 else (4656,3456,5824)
        checks = re.findall(rf";bars {n} mosaic=(-?\d+)$", log, re.M)
        matches = re.findall(rf";bars {n} seq=(\d+) error=0 pitch={pitch} bytes={pitch*h} padded=([012]) tight=([012])$",log,re.M)
        if not matches or len(checks)!=len(matches) or len(checks)>3:
            raise ValueError(f"IMX{n} incomplete buffer metadata")
        for i, (seq, padded, tight) in enumerate(matches):
            passed = checks[i]=="1" or padded!="0" or tight!="0"
            if int(seq)!=i or passed!=(i==len(matches)-1):
                raise ValueError(f"IMX{n} invalid frame sequence")
        expected = [f"imx{n} {bus}-0010: bars verified before stream",
                    f"bars {n} ready=1 validated=1 stopped=1", f"bars-exit {n} 0"]
        expected.append(f"bars {n} format={w}x{h} code=300f")
        expected.extend(f"bars-power {n} {dev} suspended" for dev in
                        ("acb3000.camss","16-0010","17-0010"))
        if any(log.count(";"+msg+"\n") != 1 for msg in expected):
            raise ValueError(f"IMX{n} frame, pattern readback or shutdown incomplete")
        if log.index(expected[0]) > log.index(expected[1]) or f"bars {n} unlink" in log:
            raise ValueError("unexpected stream or unlink order")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    audit(folder,False)
    verify(sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text())
    print("PASS both internal patterns, stream shutdown and runtime suspend")
