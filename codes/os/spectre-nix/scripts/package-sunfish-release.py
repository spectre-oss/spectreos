#!/usr/bin/env python3
"""Compress validated Sunfish userdata and generate a versioned download manifest."""
import hashlib
import json
import pathlib
import re
import struct
import subprocess
import sys

image, output = map(pathlib.Path, sys.argv[1:3])
version, commit = sys.argv[3:]
if not re.fullmatch(r"\d+\.\d+\.\d+", version) or not re.fullmatch(r"[0-9a-f]{40}", commit):
    raise SystemExit("Expected semantic version and full source SHA")
partition_size = 0x1B65FFB000
header = struct.Struct("<I4H4I")
with image.open("rb") as file:
    data = file.read(header.size)
if len(data) != header.size:
    raise SystemExit("Incomplete Android sparse image header")
magic, major, _, header_size, chunk_size, block_size, blocks, chunks, _ = header.unpack(data)
if (magic, major, header_size, chunk_size, block_size) != (0xED26FF3A, 1, 28, 12, 4096) or (
    blocks * block_size != partition_size or not chunks
):
    raise SystemExit("Android sparse image does not match the Sunfish userdata geometry")
output.mkdir(parents=True, exist_ok=False)
tag = f"sunfish-v{version}-{commit[:12]}"
parts = []
with subprocess.Popen(["zstd", "-q", "-T2", "-9", "-c", str(image)], stdout=subprocess.PIPE) as zstd:
    while data := zstd.stdout.read(1024 * 1024):
        name = f"sunfish-userdata.zst.{len(parts) + 1:03d}"
        path = output / name
        digest = hashlib.sha256()
        size = 0
        with path.open("xb") as part:
            while data:
                part.write(data)
                digest.update(data)
                size += len(data)
                if size == 1536 * 1024**2:
                    break
                data = zstd.stdout.read(min(1024 * 1024, 1536 * 1024**2 - size))
        parts.append({"name": name, "size": size, "sha256": digest.hexdigest()})
    if zstd.wait() or not parts:
        raise SystemExit("Image compression failed")

with image.open("rb") as file:
    sha256 = hashlib.file_digest(file, "sha256").hexdigest()
manifest = {
    "schema": 1, "product": "sunfish", "version": version, "commit": commit,
    "tag": tag, "partition": "userdata", "partition_size": partition_size,
    "image_size": image.stat().st_size, "image_sha256": sha256, "parts": parts,
}
(output / "sunfish.json").write_text(json.dumps(manifest, indent=2) + "\n")
(output / "SHA256SUMS").write_text(
    "".join(f"{part['sha256']}  {part['name']}\n" for part in parts)
    + f"{hashlib.sha256((output / 'sunfish.json').read_bytes()).hexdigest()}  sunfish.json\n"
)
print(tag)
