#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check explicit firmware names in a built Sunfish DTB against the inventory.

This covers only firmware-name properties. Driver-generated requests and
firmware hidden in partitions require separate audits and phone tracing.
"""

import argparse
import json
from pathlib import Path
import re
import subprocess


def firmware_names(dts: str) -> set[str]:
    names = set()
    properties = re.findall(r'(?m)^\s*firmware-name\s*=\s*([^;]+);', dts)
    for value in properties:
        if not re.fullmatch(r'\s*"[^"\n]+"\s*(?:,\s*"[^"\n]+"\s*)*', value):
            raise ValueError(f"firmware-name is not a string list: {value.strip()}")
        names.update(re.findall(r'"([^"\n]+)"', value))
    return names


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dtb", type=Path, required=True)
    parser.add_argument("--dtc", type=Path, required=True)
    parser.add_argument("--blob-free-run", type=Path,
                        help="classify names for this marked blob-free experiment run")
    args = parser.parse_args()
    if args.blob_free_run:
        run = args.blob_free_run.resolve()
        expected = run / "boot/spectreos/sm7150-google-sunfish.dtb"
        if not (run / "blob-free-experiment").is_file():
            parser.error("run lacks the blob-free-experiment marker")
        if args.dtb.resolve() != expected.resolve():
            parser.error("DTB is not the selected blob-free run's staged DTB")
    base = Path(__file__).parent
    inventory = json.loads((base / "staged-inventory.json").read_text())
    known = {name for paths in inventory.values() for name in paths}
    filter_text = (base.parent / "firmware-filter.nix").read_text()
    filtered = set(re.findall(r'^\s*"([^"\n]+)"\s*$', filter_text, re.M))
    result = subprocess.run([str(args.dtc), "-I", "dtb", "-O", "dts",
                             str(args.dtb)], check=True, capture_output=True,
                            text=True)
    try:
        names = firmware_names(result.stdout)
    except ValueError as error:
        parser.error(str(error))
    if not names:
        parser.error("no firmware-name properties found in DTB")
    for name in sorted(names):
        state = ("OPEN" if args.blob_free_run and name in known else
                 "FILTERED" if name in filtered else
                 "STAGED" if name in known else "UNCLASSIFIED")
        print(f"{state:12} {name}")
    unknown = names - known
    if unknown:
        parser.exit(1, f"{len(unknown)} explicit firmware name(s) missing from inventory\n")
    if args.blob_free_run:
        print(f"{len(names)} explicit DTB firmware names lack validated "
              "replacements; runtime requests and driver defaults require tracing")
        raise SystemExit(1)
    print(f"checked {len(names)} explicit DTB firmware names; driver defaults remain open")


if __name__ == "__main__":
    main()
