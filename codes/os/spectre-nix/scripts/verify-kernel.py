#!/usr/bin/env python3
"""Verify the unified `codes/kernel` mainline git submodule and SpectreOS kernel configs."""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

PORT = Path(__file__).resolve().parents[1]
REPO = PORT.parents[2]
KDIR = REPO / "codes/kernel"
CFG_DIR = PORT / "kernel/configs"


def main() -> int:
    if not (KDIR / "Makefile").is_file():
        raise SystemExit(
            f"codes/kernel submodule is not initialized at {KDIR}. "
            "Run: git submodule update --init codes/kernel"
        )

    # Verify both supported devices exist in the unified mainline kernel source tree
    required_files = [
        "arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-common.dtsi",
        "arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-tianma.dts",
        "arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-ebbg.dts",
        "arch/arm64/boot/dts/qcom/sm7150-google-sunfish.dts",
        "drivers/media/i2c/imx363.c",
        "drivers/gpu/drm/panel/panel-samsung-ams581vf01.c",
        "drivers/gpu/drm/panel/panel-novatek-nt36672a.c",
        "drivers/power/supply/pmi8998_fg.c",
        "drivers/power/supply/qcom_qg.c",
        "sound/soc/codecs/tas2559.c",
        "sound/soc/qcom/qdsp6/q6voice.c",
    ]
    missing = [p for p in required_files if not (KDIR / p).is_file()]
    if missing:
        raise SystemExit("codes/kernel missing expected device/driver files: " + ", ".join(missing))

    # Verify upstream mainline base tag exists so kernel stays cleanly rebaseable
    tags = subprocess.check_output(
        ["git", "-C", str(KDIR), "tag", "-l", "base-*", "--merged", "HEAD", "--sort=v:refname"],
        text=True,
    ).splitlines()
    if not tags:
        raise SystemExit("codes/kernel missing base-* upstream Torvalds marker tag")
    base_tag = tags[-1]

    # Verify zero proprietary blobs committed on top of upstream base
    changed = subprocess.check_output(
        ["git", "-C", str(KDIR), "diff", "--name-only", f"{base_tag}..HEAD"], text=True
    ).splitlines()
    bad = [p for p in changed if re.search(r"\.(mbn|fw|bin|tlv|img|elf)$", p)]
    if bad:
        raise SystemExit("Proprietary binary blobs found in codes/kernel commits: " + ", ".join(bad))

    # Verify shared NixOS kernel config symbols live in our repo
    common_cfg = (CFG_DIR / "common-nixos.config").read_text()
    for sym in (
        "CONFIG_NETFILTER_XT_MATCH_STATE=y",
        "CONFIG_NETFILTER_XT_MATCH_LIMIT=y",
        "CONFIG_NETFILTER_XT_MATCH_PKTTYPE=y",
        "CONFIG_IP_NF_MATCH_RPFILTER=y",
        "CONFIG_ZRAM_BACKEND_ZSTD=y",
        "CONFIG_CRYPTO_ZSTD=y",
        "CONFIG_SECURITY_APPARMOR=y",
        "CONFIG_SECURITY_LANDLOCK=y",
    ):
        if sym not in common_cfg:
            raise SystemExit(f"Missing required shared config symbol in common-nixos.config: {sym}")

    commits = subprocess.check_output(
        ["git", "-C", str(KDIR), "rev-list", "--count", f"{base_tag}..HEAD"], text=True
    ).strip()
    print(f"OK: codes/kernel verified ({base_tag} + {commits} SpectreOS commits, 0 proprietary blobs)")
    print("OK: shared NixOS kernel config symbols verified in codes/os/spectre-nix/kernel/configs/")
    return 0


if __name__ == "__main__":
    sys.exit(main())
