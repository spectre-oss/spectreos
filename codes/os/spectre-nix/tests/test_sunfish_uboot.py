#!/usr/bin/env python3
"""Offline unit tests for Pixel 4a (sunfish) U-Boot packaging and verification."""
from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parents[2]


def load_package():
    path = ROOT / "devices/pixel-4a/bootloader/package.py"
    spec = importlib.util.spec_from_file_location("sunfish_uboot_package", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["sunfish_uboot_package"] = mod
    spec.loader.exec_module(mod)
    return mod


pkg = load_package()


class SunfishUBootTest(unittest.TestCase):
    def test_pack_and_verify_roundtrip(self) -> None:
        uboot = bytearray(256)
        uboot[56:60] = b"ARM\x64"
        dtb = b"\xd0\x0d\xfe\xed" + bytes(40) + b"google,sunfish\0qcom,sm7150\0"
        image = pkg.build_sunfish_uboot_image(bytes(uboot), dtb)
        info = pkg.verify_sunfish_uboot_image(image)
        self.assertEqual(info["ubootBytes"], len(uboot))
        self.assertEqual(info["dtbBytes"], len(dtb))
        self.assertEqual(len(image) % 4096, 0)

        # Reject corrupted magic
        bad_magic = b"NOPE!!!!" + image[8:]
        with self.assertRaises(ValueError):
            pkg.verify_sunfish_uboot_image(bad_magic)

        # Reject wrong header version
        bad_ver = bytearray(image)
        struct.pack_into("<I", bad_ver, 40, 2)
        with self.assertRaises(ValueError):
            pkg.verify_sunfish_uboot_image(bytes(bad_ver))

        # Reject wrong device DTB
        wrong_dtb = b"\xd0\x0d\xfe\xed" + bytes(40) + b"xiaomi,beryllium\0qcom,sdm845\0"
        with self.assertRaises(ValueError):
            pkg.build_sunfish_uboot_image(bytes(uboot), wrong_dtb)

        # Reject tampered payload (SHA-1 ID mismatch)
        tampered = bytearray(image)
        tampered[4096] ^= 0xFF
        with self.assertRaises(ValueError):
            pkg.verify_sunfish_uboot_image(bytes(tampered))

    def test_uboot_submodule_and_sources_registered(self) -> None:
        if (ROOT / "sources.json").is_file():
            sources = json.loads((ROOT / "sources.json").read_text())
            self.assertEqual(sources["u-boot"]["submodule"], "codes/u-boot")
            self.assertEqual(sources["u-boot"]["repository"], "https://github.com/spectre-oss/spectre-uboot")
        gitmodules = (REPO / ".gitmodules").read_text()
        self.assertIn("codes/u-boot", gitmodules)
        self.assertIn("spectre-uboot.git", gitmodules)
        self.assertTrue((ROOT / "scripts/build-uboot.sh").is_file())
        self.assertTrue((ROOT / "devices/pixel-4a/bootloader/default.nix").is_file())


if __name__ == "__main__":
    unittest.main()
