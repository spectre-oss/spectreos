"""Audit the non-streaming camera identity trial after USB and Fastboot recovery."""
from pathlib import Path
import re
import sys
from verify_titan import audit, registered, trace


MODELS = {"front": ("371", "0010"), "aux": ("376", "0010"), "main": ("519", "001a")}


def identity(log, marker="front"):
    model, address = MODELS[marker]
    adapters = registered(log)
    pairs, faults = trace(log, True)
    if faults:
        raise ValueError(f"Titan power faults {faults}")
    hits = re.findall(rf";imx{model} (\d+)-{address}: {marker}-id chip=0{model} power-off=0$", log, re.M)
    if sum(log.count(m+"-id ") for m in MODELS) != 1 or len(hits) != 1 or "i2c-" + hits[0] not in adapters:
        raise ValueError("Missing or ambiguous sensor identification and shutdown")
    return hits[0]


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    audit(folder, False)
    if not (folder / "recovery").is_file():
        raise SystemExit("Missing Fastboot recovery")
    log = sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text()
    import argparse
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group()
    for name in MODELS:
        group.add_argument(f"--{name}-id", dest="name", action="store_const", const=name)
    marker = parser.parse_args(sys.argv[2:]).name or "front"
    print("PASS", "0"+MODELS[marker][0], "shutdown returned 0, CCI adapter", identity(log, marker))
