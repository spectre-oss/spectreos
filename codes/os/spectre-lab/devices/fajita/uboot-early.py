# SPDX-License-Identifier: GPL-2.0-only
"""Package the U-Boot monitor and raw Lab Image in one ABL allocation."""
from pathlib import Path
import struct

stage = bytearray(Path("stage").read_bytes())
image = Path("Image").read_bytes()
assert stage[56:60] == image[56:60] == b"ARM\x64"
assert len(stage) < 1 << 20 and struct.unpack_from("<Q", stage, 16)[0] < 4 << 20
span = (6 << 20) + struct.unpack_from("<Q", image, 16)[0]
assert span < 30 << 20
struct.pack_into("<QQ", stage, 8, 0, span)
Path("stage").write_bytes((stage.ljust(4 << 20, b"\0") + image).ljust(span, b"\0"))
