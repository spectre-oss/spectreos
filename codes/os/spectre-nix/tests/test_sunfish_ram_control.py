# SPDX-License-Identifier: MIT
"""Offline checks for the Sunfish diagnostic wrapper."""

import hashlib
from pathlib import Path
import runpy
import tempfile
import unittest

builder = runpy.run_path(str(Path(__file__).resolve().parents[1] /
                             "devices/pixel-4a/firmware/build-uboot-embedded-control.py"))


class RamControlTest(unittest.TestCase):
    def test_require_reset_and_volatile_environment(self):
        check = builder["check_ram_config"]
        config = [f"CONFIG_{s}=y" for s in (
            "ENV_IS_NOWHERE", "EFI_VARIABLE_NO_STORE", "AUTOBOOT",
            "SYSRESET_CMD_RESET", "SYSRESET_PSCI")]
        check(config)
        for flag in config:
            with self.subTest(flag=flag), self.assertRaises(RuntimeError):
                check([line for line in config if line != flag])
        for flag in ("UFS", "SCSI", "MMC", "FASTBOOT_FLASH", "USB_STORAGE",
                     "EFI_VARIABLE_FILE_STORE", "EFI_CAPSULE_ON_DISK", "PANIC_HANG"):
            with self.subTest(flag=flag), self.assertRaises(RuntimeError):
                check(config + [f"CONFIG_{flag}=y"])

    def test_reject_modified_or_incomplete_kernel(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            config = root / "config"
            config.write_text("CONFIG_EFI_ZBOOT=y\n")
            digest = hashlib.sha256(config.read_bytes()).hexdigest()
            (root / "SHA256SUMS").write_text(f"{digest}  config\n")
            with self.assertRaisesRegex(ValueError, "EFI_STUB"):
                builder["display_payload"](root, root / "busybox")
            config.write_text("CONFIG_EFI_ZBOOT=n\n")
            with self.assertRaisesRegex(ValueError, "hash mismatch"):
                builder["display_payload"](root, root / "busybox")

    def test_return_requires_builtin_pon_path(self):
        symbols = ("REBOOT_MODE", "POWER_RESET_QCOM_PON", "SPMI_MSM_PMIC_ARB",
                   "MFD_SPMI_PMIC")
        for missing in symbols:
            config = [f"CONFIG_{s}=y" for s in symbols if s != missing]
            with self.subTest(missing=missing), self.assertRaisesRegex(ValueError, missing):
                builder["check_bootloader_return"](config, b"")

    def test_module_requires_exact_manifest(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            manifest = root / "SHA256SUMS"
            manifest.write_bytes(b"")
            with self.assertRaisesRegex(ValueError, "manifest digest mismatch"):
                builder["display_payload"](root, root / "busybox", module_manifest="0"*64)

    def test_duplicate_manifest_entry_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "SHA256SUMS").write_text(("0"*64 + "  config\n") * 2)
            with self.assertRaisesRegex(ValueError, "duplicate staged file"):
                builder["display_payload"](root, root / "busybox")

    def test_module_requires_safe_release_and_busybox(self):
        probe = runpy.run_path(str(Path(__file__).resolve().parents[1] /
                                   "devices/pixel-4a/firmware/nfc/build-ram-probe.py"))
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "bin").mkdir()
            (root / "bin/busybox").write_bytes(b"insmod\0")
            for version in ('1"bad', "7.4.0\n", "../7.4.0", "7$(uname)"):
                with self.subTest(version=version), self.assertRaisesRegex(ValueError, "identity"):
                    probe["cdc_acm_check"](root, version, "1"*64, b"")
            with self.assertRaisesRegex(ValueError, "sha256sum"):
                probe["cdc_acm_check"](root, "7.4.0", "1"*64, b"")
