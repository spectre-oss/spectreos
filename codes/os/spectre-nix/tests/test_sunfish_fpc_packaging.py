# SPDX-License-Identifier: MIT
"""Check the experiment's package boundary with synthetic Nix metadata."""
import contextlib
import io
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


AUDITS = Path(__file__).resolve().parents[1] / "devices/pixel-4a/firmware"


class FingerprintPackaging(unittest.TestCase):
    def test_graph(self):
        audit = runpy.run_path(str(AUDITS / "audit-derivation-firmware.py"))
        prefix = "/nix/store/" + "a" * 32 + "-"
        root = prefix + "system.drv"
        base = [root] + [prefix + name + ".drv" for name in audit["REQUIRED_NAMES"]]
        for name in ("other", "sunfish-fpc", "unit-sunfish-fpc-service.service",
                     "unit-sunfish-fpc-storage.service"):
            with self.subTest(name=name):
                paths = base + [prefix + name + ".drv"]
                result = subprocess.CompletedProcess([], 0, "\n".join(paths), "")
                with patch.object(sys, "argv", ["audit", root]), \
                     patch.object(subprocess, "run", return_value=result), \
                     contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(audit["main"](), int(name != "other"))

    def test_realized_files_without_firmware_tree(self):
        script = AUDITS / "audit-closure-firmware.py"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            package = root / "pkg"
            (package / "bin").mkdir(parents=True)
            listing = root / "paths"
            listing.write_text(str(package) + "\n")
            for name in ("bin/other", "bin/sunfish-fpc", "sunfish-fpc-service.py",
                         "sunfish-fpc-storage.service", "sunfish-fpc-service.service"):
                with self.subTest(name=name):
                    file = package / name
                    file.touch()
                    result = subprocess.run([sys.executable, script, "--closure-file", listing],
                                            capture_output=True, text=True)
                    file.unlink()
                    self.assertEqual(result.returncode, int(name != "bin/other"), result.stderr)
                    self.assertEqual("FINGERPRINT LAB PACKAGE" in result.stdout, name != "bin/other")
