#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Inspect a proposed AArch64 dependency set without running target code."""
import argparse
import gzip
import hashlib
from pathlib import Path
import re
import stat
import subprocess


def metadata(path):
    report = subprocess.check_output(
        ["readelf", "-W", "-h", "-l", "-d", "-V", path], text=True,
        env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"})
    for field in ("Class:.*ELF64", "Data:.*little endian", "Machine:.*AArch64"):
        if not re.search(field, report):
            raise ValueError(f"{path}: expected {field}")
    if re.search(r"\((?:RUNPATH|RPATH)\)", report):
        raise ValueError(f"{path}: unexpected embedded loader path")
    interpreter = re.findall(r"Requesting program interpreter: ([^\]]+)", report)
    provided = set(re.findall(r"Rev: .*?Index: .*?Name: (\S+)", report))
    required = set()
    for line in report.split("Version needs section")[-1].splitlines():
        if "File: " in line:
            provider = line.split("File: ")[1].split()[0]
        elif "Name: " in line and "Flags: " in line and "Version: " in line:
            required.add((provider, line.split("Name: ")[1].split()[0]))
    return interpreter, provided, required, re.findall(r"\(NEEDED\).*?\[([^\]]+)\]", report)


def archive_files(data):
    """Read the Lab's single newc archive without extracting paths on the host."""
    entries = {}
    pos = 0
    while True:
        header = data[pos:pos + 110]
        if not re.fullmatch(b"070701[0-9a-fA-F]{104}", header):
            raise ValueError("invalid or truncated newc header")
        fields = [int(header[i:i+8], 16) for i in range(6, 110, 8)]
        mode, links, size, length = fields[1], fields[4], fields[6], fields[11]
        pos += 110
        raw = data[pos:pos+length]
        if len(raw) != length or not raw.endswith(b"\0") or raw.count(b"\0") != 1:
            raise ValueError("invalid archive name")
        name = raw[:-1].decode()
        start = (pos + length + 3) & ~3
        pos = (start + size + 3) & ~3
        if pos > len(data):
            raise ValueError("truncated archive entry")
        if name == "TRAILER!!!":
            if size or data[pos:].strip(b"\0"):
                raise ValueError("unexpected data at or after trailer")
            return entries
        if name == "." and stat.S_ISDIR(mode):
            continue
        name = name.removeprefix("./")
        if any(part in ("", ".", "..") for part in name.split("/")):
            raise ValueError("noncanonical archive path")
        dest = "/" + name
        if dest in entries:
            raise ValueError(f"duplicate archive entry: {dest}")
        entries[dest] = mode, links, hashlib.sha256(memoryview(data)[start:start+size]).hexdigest()


def verify_files(entries, expected):
    for name, digest in expected.items():
        if name not in entries:
            continue
        for parent in Path(name).parents:
            if str(parent) in entries and not stat.S_ISDIR(entries[str(parent)][0]):
                raise ValueError(f"unexpected archive parent: {parent}")
        mode, links, actual = entries[name]
        if not stat.S_ISREG(mode) or links != 1:
            raise ValueError(f"expected standalone regular file: {name}")
        if name in ("/bin/lab-gpu", "/lib/ld-linux-aarch64.so.1") and not mode & 0o111:
            raise ValueError(f"not executable: {name}")
        if digest != actual:
            raise ValueError(f"archive digest mismatch: {name}")
    return sorted(expected.keys() - entries.keys())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("initramfs", type=Path)
    parser.add_argument("--sysroot", type=Path, default=Path("/usr/aarch64-linux-gnu"))
    args = parser.parse_args()
    archive = args.initramfs.read_bytes()
    print("initramfs", hashlib.sha256(archive).hexdigest())
    entries = archive_files(gzip.decompress(archive))
    todo = {"/bin/lab-gpu": args.root / "bin/lab-gpu"}
    # Mesa opens this backend at runtime. DT_NEEDED alone misses it.
    todo["/usr/lib/gbm/dri_gbm.so"] = args.root / "usr/lib/gbm/dri_gbm.so"
    provided, required = set(), set()
    expected = {}
    while todo:
        dest, path = todo.popitem()
        if dest in expected:
            continue
        interp, exports, imports, deps = metadata(path)
        provided.update((path.name, version) for version in exports)
        required.update(imports)
        if dest == "/bin/lab-gpu":
            if interp != ["/lib/ld-linux-aarch64.so.1"]:
                raise ValueError(f"unexpected interpreter {interp}")
            todo[interp[0]] = args.sysroot / interp[0][1:]
        sha = hashlib.sha256(path.read_bytes()).hexdigest()
        expected[dest] = sha
        print(dest, sha, "needs", ",".join(deps) or "-")
        for name in deps:
            if "/" in name:
                raise ValueError(f"unexpected dependency path {name}")
            library = args.root / "usr/lib" / name
            if library.is_file():
                todo["/usr/lib/" + name] = library
            else:
                library = args.sysroot / "lib" / name
                if not library.is_file():
                    raise ValueError(f"unresolved dependency {name}")
                todo["/lib/" + name] = library
    if required - provided:
        raise ValueError(f"unresolved version requirements {sorted(required - provided)}")
    print("Resolved version requirements:", len(required))
    missing = verify_files(entries, expected)
    if missing:
        print("BLOCKED missing from initramfs:", *missing)
        return 2
    print("Staged runtime bytes match. Device loading and execution remain untested.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
