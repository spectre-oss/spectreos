#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Audit realized lib/firmware trees against the Sunfish blob-free goal.

This checks firmware files only. It cannot prove a boot chain, kernel image,
Nix closure, or phone is free of proprietary software.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


# Pinned wireless-regdb-2026.05.30 output in the project's local Nix store.
# Review the license, signer and kernel certificate before changing these.
PUBLIC_DATA = {
    "regulatory.db": "2fb33ca0074db573e05ef7dd50bb45b63c0ff98b7e852e1105ebad536fae8e6b",
    "regulatory.db.p7s": "c941c08f51c93e46722293b85631604c3740d86c3de0c75f79aef50d2e919179",
}
PUBLIC_STORE_OUTPUT = re.compile(r"^[a-z0-9]{32}-wireless-regdb-2026\.05\.30(-zstd)?$")


def pinned_public_link(path, root, rel):
    """Return the file behind one exact Nix regulatory-data link, if safe."""
    base = rel.removesuffix(".zst")
    if base not in PUBLIC_DATA:
        return None
    target = Path(os.readlink(path))
    if (not target.is_absolute() or not target.is_relative_to("/nix/store")
            or len(target.parts) != 7 or target.parts[-3:] != ("lib", "firmware", rel)
            or not PUBLIC_STORE_OUTPUT.fullmatch(target.parts[3])
            or rel.endswith(".zst") != target.parts[3].endswith("-zstd")):
        return None
    parts = root.parts
    positions = [index for index in range(len(parts) - 1)
                 if parts[index:index + 2] == ("nix", "store")]
    if not positions:
        return None
    prefix = Path(*parts[:positions[-1]])
    local = prefix / target.relative_to("/")
    if local.is_symlink() or not local.is_file():
        return None
    return local


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def sha256_zstd(path):
    """Hash a bounded decompressed regulatory file, never its wrapper."""
    digest = hashlib.sha256()
    try:
        process = subprocess.Popen(["zstd", "-dcq", "--", str(path)],
                                   stdout=subprocess.PIPE,
                                   stderr=subprocess.DEVNULL)
    except OSError:
        return None
    size = 0
    try:
        while chunk := process.stdout.read(64 * 1024):
            size += len(chunk)
            if size > 1024 * 1024:
                process.kill()
                process.wait(timeout=5)
                return None
            digest.update(chunk)
        return digest.hexdigest() if process.wait(timeout=5) == 0 else None
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
        return None
    finally:
        process.stdout.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("firmware_dirs", type=Path, nargs="+",
                        help="realized lib/firmware directories to inspect")
    args = parser.parse_args()
    inventory = json.loads((Path(__file__).with_name("staged-inventory.json")).read_text())
    groups = {name: group for group, names in inventory.items()
              for name in names if group != "regulatory_data"}
    if len(groups) != sum(len(names) for group, names in inventory.items()
                          if group != "regulatory_data"):
        parser.error("duplicate name in staged inventory")

    rejected = 0
    scanned = 0
    validated_links = 0
    for root in args.firmware_dirs:
        if not root.is_dir() or root.is_symlink():
            parser.error(f"not a real firmware directory: {root}")
        seen_public = {"plain": set(), "zstd": set()}
        entries = sorted(root.rglob("*"))
        for path in entries:
            rel = path.relative_to(root).as_posix()
            if path.is_symlink():
                public = pinned_public_link(path, root, rel)
                base = rel.removesuffix(".zst")
                actual = (sha256_zstd(public) if rel.endswith(".zst") else sha256(public)) \
                    if public is not None else None
                if actual is not None and actual == PUBLIC_DATA[base]:
                    print(f"PUBLIC DATA LINK {root}: {rel} -> {public}")
                    seen_public["zstd" if rel.endswith(".zst") else "plain"].add(base)
                    validated_links += 1
                else:
                    print(f"UNREVIEWED symlink {root}: {rel}")
                    rejected += 1
                continue
            if path.is_dir():
                continue
            if not path.is_file():
                print(f"UNREVIEWED special file {root}: {rel}")
                rejected += 1
                continue
            scanned += 1
            compressed = rel.endswith(".zst")
            public_name = rel[:-4] if compressed else rel
            if public_name in PUBLIC_DATA:
                actual = sha256_zstd(path) if compressed else sha256(path)
                if actual == PUBLIC_DATA[public_name]:
                    print(f"PUBLIC DATA {root}: {rel} content-sha256={actual}")
                    seen_public["zstd" if compressed else "plain"].add(public_name)
                else:
                    print(f"UNREVIEWED changed public data {root}: {rel} sha256={actual}")
                    rejected += 1
            elif public_name in groups:
                print(f"OPEN {groups[public_name]} {root}: {rel}")
                rejected += 1
            else:
                print(f"UNREVIEWED {root}: {rel}")
                rejected += 1

        for encoding, seen in seen_public.items():
            if seen and seen != PUBLIC_DATA.keys():
                print(f"UNREVIEWED incomplete {encoding} regulatory.db / "
                      f"regulatory.db.p7s pair in {root}")
                rejected += 1
    print(f"firmware regular files={scanned} validated public links={validated_links} "
          f"unresolved={rejected}")
    return 1 if rejected else 0


if __name__ == "__main__":
    sys.exit(main())
