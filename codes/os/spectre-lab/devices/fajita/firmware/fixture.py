# SPDX-License-Identifier: GPL-2.0-only
"""Extract the pinned Linux writer as an independent test fixture."""
from hashlib import sha256
from pathlib import Path
import sys

root = Path(sys.argv[1]) / "drivers/gpu/drm/msm/adreno"


def source(name, digest):
    data = (root / name).read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError(f"review changed Linux source before updating {name}")
    return data.decode()


h = source("a6xx_hfi.h", "1e53d022fccaec3d658a4e939d0572c5711597fc8db5c4dec97ca08ee365c7e2")
c = source("a6xx_hfi.c", "1758d381934a5ce8131fa500d4e02601e07af5c0b810eccd23a7d5b642204da9")
print(h.split("#ifndef")[0], c.split("#include")[0])
print("typedef uint32_t u32;\n#define __packed __attribute__((packed))")
print(h[h.index("#define HFI_H2F_MSG_INIT"):h.index("#define HFI_H2F_MSG_ACD")])
begin = c.index("static void a6xx_build_bw_table(")
print(c[begin:c.index("\n}", begin)+2])
