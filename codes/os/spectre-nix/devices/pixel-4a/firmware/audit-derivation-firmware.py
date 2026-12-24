#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Preflight known Sunfish firmware derivations in an unrealized Nix graph.

This name-based check cannot certify firmware bytes, other package contents,
early boot partitions, or a realized closure. Run the file auditor afterward.
"""

import argparse
from pathlib import Path
import re
import subprocess
import sys


# These packages require the signed fingerprint app even when no image
# is present in a conventional firmware tree.
FPC_LAB = {
    "sunfish-fpc",
    "unit-sunfish-fpc-service.service",
    "unit-sunfish-fpc-storage.service",
}
PRIVATE_PREFIXES = (
    "sunfish-linux-firmware",
    "sunfish-firmware",
    "sunfish-early-firmware",
    "linux-firmware",
)
REQUIRED_NAMES = (
    "sunfish-no-firmware-experiment",
    "sunfish-no-firmware-experiment-zstd",
    "wireless-regdb-2026.05.30",
    "wireless-regdb-2026.05.30-zstd",
)
STORE_NAME = re.compile(r"^[a-z0-9]{32}-(.+)\.drv$")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", help="Nix toplevel derivation path")
    parser.add_argument("--store", help="local Nix store root")
    args = parser.parse_args()
    command = ["nix-store"]
    if args.store:
        command += ["--store", args.store]
    command += ["--query", "--requisites", args.root]
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode:
        parser.error(result.stderr.strip())
    paths = result.stdout.splitlines()
    if not paths or args.root not in paths:
        parser.error("empty graph or missing root derivation")
    names = set()
    for path in paths:
        if not path.endswith(".drv"):
            continue
        match = STORE_NAME.fullmatch(Path(path).name)
        if not match:
            parser.error(f"invalid derivation path: {path}")
        names.add(match.group(1))
    forbidden = sorted(name for name in names
                       if any(name == prefix or name.startswith(prefix + "-")
                              for prefix in PRIVATE_PREFIXES))
    lab = sorted(names & FPC_LAB)
    for name in lab:
        print(f"FINGERPRINT LAB DERIVATION {name}")
    missing = sorted(set(REQUIRED_NAMES) - names)
    for name in forbidden:
        print(f"PRIVATE FIRMWARE DERIVATION {name}")
    for name in missing:
        print(f"MISSING EXPECTED DERIVATION {name}")
    print(f"graph members={len(paths)} derivation names={len(names)} "
          f"forbidden={len(forbidden) + len(lab)} missing={len(missing)}")
    return 1 if forbidden or lab or missing else 0


if __name__ == "__main__":
    sys.exit(main())
