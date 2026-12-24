"""Correlate Titan power warnings with scoped CCI clock lookups."""
import argparse
from pathlib import Path
import re
from verify_media import registered, audit


def trace(log, ordered):
    setup = f"titan-lab ordered={int(ordered)} cci=1 gcc=1 link={int(ordered)}"
    if log.count(";" + setup + "\n") != 1:
        raise ValueError("device link setup mismatch")
    pairs = []
    opened = None
    faults = []
    for line in log.splitlines():
        if ";" not in line:
            continue
        header, msg = line.split(";", 1)
        if not (msg.startswith("titan-lab ") or "titan_top_gdsc status stuck" in msg
                or "WARNING: drivers/clk/qcom/gdsc.c" in msg):
            continue
        us = int(header.split(",")[2])
        if msg == setup:
            continue
        if msg == "titan-lab lookup=-517" and not ordered:
            faults.append((us, None, "GCC not ready"))
            continue
        if msg == f"titan-lab begin ordered={int(ordered)}" and opened is None:
            opened = us
        elif re.fullmatch(r"titan-lab released bound=[01]", msg) and opened is not None:
            pairs.append((opened, us, int(msg[-1])))
            opened = None
        elif msg.startswith("titan-lab "):
            raise ValueError(msg)
        else:
            faults.append((us, opened, msg.split(",")[0]))
    if opened is not None or not pairs or pairs[-1][-1] != 1:
        raise ValueError("unbalanced clock trace or no successful binding")
    return pairs, faults


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("folder", type=Path)
    p.add_argument("--ordered", action="store_true")
    args = p.parse_args()
    audit(args.folder, False)
    log = sorted(args.folder.glob("snapshot-*.kmsg"))[-1].read_text()
    print(registered(log))
    pairs, faults = trace(log, args.ordered)
    print("CCI start, release in us and bind status", pairs)
    if faults:
        raise SystemExit(f"Power faults {faults}")
    print("PASS balanced CCI probes without GDSC warnings")
