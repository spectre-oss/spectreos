"""Simulate the read-only recovery gate without access to USB."""
from contextlib import redirect_stdout
import importlib.util
import io
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/check-pixel4a-recovery.py"
spec = importlib.util.spec_from_file_location("gate", SCRIPT)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class Recovery(unittest.TestCase):
    def test_power_preflight(self):
        for responses, allowed in [
            (["Good", "Good", "  health: 2"], True),
            (["Dead"], False),
            (["Good", "Over voltage"], False),
            (["Good", ""], False),
            (["Good", "Good", "health: 4"], False),
            (["Good", "Good", "UPDATES STOPPED\nhealth: 2"], False),
            (["Good", "Good", "health: 2\nhealth: 4"], False),
            (["Good", "Good", ""], False),
        ]:
            with self.subTest(responses=responses), patch.object(
                    gate, "command", side_effect=responses), redirect_stdout(io.StringIO()):
                self.assertEqual(gate.check_power("original"), allowed)

    def check_gate(self, entries, expected, slot="_b"):
        props = {"ro.product.device": "sunfish", "ro.boot.slot_suffix": slot,
                 "sys.boot_completed": "1", "init.svc.bootanim": "stopped"}

        def fake(*args):
            if args == ("adb", "devices"):
                return "List of devices attached\n" + entries
            if args == ("fastboot", "devices"):
                return ""
            self.assertEqual(args[:-1], ("adb", "-s", "original", "shell", "getprop"))
            return props[args[-1]]

        out = io.StringIO()
        with patch.object(gate, "command", fake), redirect_stdout(out), \
                patch("sys.argv", ["gate", "--expected-serial", "original"]):
            self.assertEqual(gate.main(), expected)
        self.assertNotIn("original", out.getvalue())
        self.assertNotIn("replacement", out.getvalue())

    def test_return(self):
        self.check_gate("original device", 0)

    def test_swap(self):
        self.check_gate("replacement device", 2)

    def test_wrong_slot(self):
        self.check_gate("original device", 2, "_a")

    def test_ambiguous(self):
        self.check_gate("original device\nreplacement unauthorized", 2)

    def test_timeout_privacy(self):
        exc = subprocess.TimeoutExpired(["adb", "-s", "original"], 10)
        with patch.object(subprocess, "run", side_effect=exc), self.assertRaises(RuntimeError) as err:
            gate.adb_property("original", "sys.boot_completed")
        self.assertNotIn("original", str(err.exception))
