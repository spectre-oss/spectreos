#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Audit firmware files and link chains embedded in a Pixel initrd.

This inspects archive names, public regulatory bytes, and exact Nix-store
firmware links. It cannot replace realized closure, boot-chain, or phone audits.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile


def archive_bytes(archive, entry):
    process = subprocess.Popen(["bsdtar", "-xOf", str(archive), entry],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    data = process.stdout.read(1024 * 1024 + 1)
    if len(data) > 1024 * 1024:
        process.kill()
        process.wait()
        return None
    return data if process.wait() == 0 else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("initrd", type=Path)
    args = parser.parse_args()
    if not args.initrd.is_file():
        parser.error("initrd does not exist")
    inventory = json.loads((Path(__file__).with_name("staged-inventory.json")).read_text())
    tracked = {name: group for group, names in inventory.items()
               if group != "regulatory_data" for name in names}
    public = runpy.run_path(str(Path(__file__).with_name("audit-blob-free-firmware.py")))
    public_data = public["PUBLIC_DATA"]
    result = subprocess.run(["bsdtar", "-tf", str(args.initrd)],
                            capture_output=True, text=True, check=False)
    if result.returncode:
        parser.error(f"cannot list initrd: {result.stderr.strip()}")
    detail = subprocess.run(["bsdtar", "-tvf", str(args.initrd)],
                            capture_output=True, text=True, check=False)
    if detail.returncode:
        parser.error(f"cannot inspect initrd entries: {detail.stderr.strip()}")
    rejected = 0
    entries = result.stdout.splitlines()
    detail_lines = detail.stdout.splitlines()
    if len(entries) != len(detail_lines):
        parser.error("initrd entry and type listings differ")
    archived = {}
    for entry, line in zip(entries, detail_lines):
        normalized = entry.removeprefix("./").rstrip("/")
        kind = line[:1]
        target = line.split(" -> ", 1)[1] if kind == "l" and " -> " in line else None
        archived[normalized] = (kind, target)
    verified_links = 0
    for entry, line in zip(entries, detail_lines):
        normalized = entry.removeprefix("./").rstrip("/")
        kind, target = archived[normalized]
        if normalized == "lib/firmware" and kind == "l":
            match = re.fullmatch(
                r"/nix/store/[a-z0-9]{32}-firmware/lib/firmware", target or ""
            )
            if not match or archived.get(target.lstrip("/"), (None,))[0] != "d":
                print(f"UNREVIEWED firmware root link {entry}")
                rejected += 1
            else:
                verified_links += 1
        for marker in ("lib/firmware/", "share/uncompressed-firmware/"):
            if normalized.startswith(marker):
                relative = normalized[len(marker):]
            elif f"/{marker}" in normalized:
                relative = normalized.split(f"/{marker}", 1)[1]
            else:
                continue
            name = relative.removesuffix(".zst")
            if kind == "l":
                target_path = Path(target or "")
                parts = target_path.parts
                valid = (
                    name in public_data and len(parts) == 7 and
                    parts[:3] == ("/", "nix", "store") and
                    public["PUBLIC_STORE_OUTPUT"].fullmatch(parts[3]) and
                    parts[4:] == ("lib", "firmware", relative) and
                    archived.get(target.lstrip("/"), (None,))[0] == "-"
                )
                if valid:
                    verified_links += 1
                else:
                    print(f"UNREVIEWED firmware link {entry}")
                    rejected += 1
            elif kind != "d" and name in tracked:
                print(f"OPEN {tracked[name]} {entry}")
                rejected += 1
            elif kind != "d" and name in public_data:
                data = archive_bytes(args.initrd, entry)
                if data is None:
                    actual = None
                elif relative.endswith(".zst"):
                    with tempfile.TemporaryDirectory(prefix="sunfish-regdb-") as temp:
                        compressed = Path(temp) / "regdb.zst"
                        compressed.write_bytes(data)
                        actual = public["sha256_zstd"](compressed)
                else:
                    actual = hashlib.sha256(data).hexdigest()
                if actual != public_data[name]:
                    print(f"UNREVIEWED changed public data {entry}")
                    rejected += 1
            elif kind != "d":
                print(f"UNREVIEWED firmware {entry}")
                rejected += 1
            break
    print(f"initrd entries={len(entries)} verified firmware links={verified_links} "
          f"unresolved firmware entries={rejected}")
    return 1 if rejected else 0


if __name__ == "__main__":
    sys.exit(main())
