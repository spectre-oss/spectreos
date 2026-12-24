#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Find conventional firmware trees in a realized Nix closure and audit them.

This checks conventional firmware paths and known Sunfish FPC lab files. It cannot certify executable
content elsewhere in the closure, an initrd, firmware partitions, or ROM.
"""

import argparse
import os
from pathlib import Path
import subprocess
import sys


FIRMWARE_PATHS = (Path("lib/firmware"), Path("share/uncompressed-firmware"))


def resolve_store_member(path, store_root, parser):
    for _ in range(8):
        if not path.is_symlink():
            return path
        target = Path(os.readlink(path))
        if target.is_absolute() and store_root and target.is_relative_to("/nix/store"):
            path = store_root / target.relative_to("/")
        elif target.is_absolute() and not store_root and target.is_relative_to("/nix/store"):
            path = target
        elif not target.is_absolute():
            path = Path(os.path.normpath(path.parent / target))
        else:
            parser.error(f"closure symlink escapes the local store: {path} -> {target}")
        if store_root and not path.is_relative_to(store_root / "nix/store"):
            parser.error(f"closure symlink escapes the local store: {path}")
    parser.error(f"closure symlink loop: {path}")


def closure_paths(args, parser):
    if args.closure_file:
        lines = args.closure_file.read_text().splitlines()
    else:
        cmd = ["nix-store"]
        if args.store:
            cmd += ["--store", args.store]
        cmd += ["--query", "--requisites", str(args.root)]
        result = subprocess.run(cmd, text=True, capture_output=True, check=False)
        if result.returncode:
            parser.error(f"Nix closure query failed: {result.stderr.strip()}")
        lines = result.stdout.splitlines()
    paths = sorted({Path(line.strip()) for line in lines if line.strip()})
    store = None
    if args.store and args.store != "/":
        store = Path(args.store)
        if not store.is_absolute() or not (store / "nix/store").is_dir():
            parser.error("--store must be a local store root containing nix/store")
        for path in paths:
            if not path.is_relative_to("/nix/store") or len(path.parts) != 4:
                parser.error(f"unexpected Nix store member: {path}")
        paths = [store / path.relative_to("/") for path in paths]
    if not paths:
        parser.error("empty closure path list")
    paths = sorted({resolve_store_member(path, store, parser) for path in paths})
    for path in paths:
        if (not path.is_absolute() or not path.exists()
                or not (path.is_dir() or path.is_file())):
            parser.error(f"invalid or unrealized closure member: {path}")
    return paths


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs="?", type=Path, help="realized Nix store path")
    parser.add_argument("--store", help="Nix store root for the query")
    parser.add_argument("--closure-file", type=Path,
                        help="newline-separated realized paths (for offline fixtures)")
    args = parser.parse_args()
    if bool(args.root) == bool(args.closure_file):
        parser.error("provide a root or --closure-file, exactly once")
    if args.store and args.closure_file:
        parser.error("--store requires a Nix root query")

    paths = closure_paths(args, parser)
    firmware = []
    rejected = 0
    standalone = 0
    for member in paths:
        if member.is_dir() and (
            (member / "bin/sunfish-fpc").is_file()
            or (member / "sunfish-fpc-service.py").is_file()
            or (member / "sunfish-fpc-storage.service").is_file()
            or (member / "sunfish-fpc-service.service").is_file()
        ):
            print(f"FINGERPRINT LAB PACKAGE {member}")
            rejected += 1
        if member.is_file():
            standalone += 1
            continue
        for suffix in FIRMWARE_PATHS:
            candidate = member / suffix
            if candidate.is_symlink():
                print(f"UNREVIEWED firmware symlink: {candidate}")
                rejected += 1
            elif candidate.exists():
                if candidate.is_dir():
                    firmware.append(candidate)
                else:
                    print(f"UNREVIEWED non-directory firmware path: {candidate}")
                    rejected += 1

    print(f"closure members={len(paths)} standalone files={standalone} "
          f"firmware trees={len(firmware)} unreviewed paths={rejected}")
    if firmware:
        result = subprocess.run([sys.executable,
            str(Path(__file__).with_name("audit-blob-free-firmware.py")),
            *map(str, firmware)], check=False)
        if result.returncode:
            rejected += 1
    else:
        print("No conventional firmware trees found; this is not a full closure audit")
    return 1 if rejected else 0


if __name__ == "__main__":
    sys.exit(main())
