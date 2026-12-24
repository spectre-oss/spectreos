#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Host unit tests for Beryllium display-OFF screen-control.py."""
from __future__ import annotations

import importlib.util
import os
import pty
import threading
import unittest
from pathlib import Path
from unittest import mock

MOD_PATH = Path(__file__).resolve().parent / "screen-control.py"
spec = importlib.util.spec_from_file_location("screen_control", MOD_PATH)
assert spec and spec.loader
sc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sc)


class ScreenControlTest(unittest.TestCase):
    def _pty_exchange(self, action: str, reply_line: bytes) -> str:
        master, slave = pty.openpty()
        received = []

        def responder():
            data = os.read(master, 64)
            received.append(data)
            os.write(master, reply_line)

        t = threading.Thread(target=responder, daemon=True)
        t.start()
        try:
            result = sc.exchange(slave, action, timeout_s=2.0)
        finally:
            t.join(timeout=2.0)
            os.close(slave)
            os.close(master)
        self.assertEqual(received, [f"{action}\n".encode("ascii")])
        return result

    def test_exchange_valid_replies(self) -> None:
        self.assertEqual(self._pty_exchange("OFF", b"BERYLLIUM-SCREEN OFF\n"), "OFF")
        self.assertEqual(self._pty_exchange("STATUS", b"BERYLLIUM-SCREEN OFF\n"), "OFF")
        self.assertEqual(self._pty_exchange("STATUS", b"BERYLLIUM-SCREEN ON\n"), "ON")
        self.assertEqual(self._pty_exchange("FASTBOOT", b"BERYLLIUM-SCREEN FASTBOOT\n"), "FASTBOOT")

    def test_exchange_rejects_unexpected_reply(self) -> None:
        with self.assertRaises(RuntimeError):
            self._pty_exchange("OFF", b"BERYLLIUM-SCREEN INVALID\n")
        with self.assertRaises(RuntimeError):
            self._pty_exchange("OFF", b"BERYLLIUM-SCREEN ON\n")

    def test_open_tty_retries_udev_permission_error(self) -> None:
        calls = {"n": 0}

        def fake_open(_path, _flags):
            calls["n"] += 1
            if calls["n"] < 3:
                raise PermissionError(13, "Permission denied")
            return 42

        with mock.patch("os.open", side_effect=fake_open), mock.patch("time.sleep"):
            self.assertEqual(sc.open_tty_with_retry(Path("/dev/ttyACM0"), wait_s=2.0), 42)
        self.assertEqual(calls["n"], 3)

    def test_park_already_parked_skips_fastboot_boot(self) -> None:
        with (
            mock.patch.object(sc, "recorded_serial", return_value="c2aa50ba"),
            mock.patch.object(sc, "find_screen_port", return_value=("1-7.2.1", Path("/dev/ttyACM0"))),
            mock.patch.object(sc, "send_command", side_effect=["OFF", "OFF"]) as send_mock,
            mock.patch("subprocess.run") as run_mock,
        ):
            self.assertEqual(sc.cmd_park(5.0), 0)
            run_mock.assert_not_called()
            self.assertEqual(send_mock.call_args_list, [mock.call("OFF", wait_s=5.0), mock.call("STATUS", wait_s=5.0)])

    def test_park_from_fastboot_verifies_and_boots_ram_image(self) -> None:
        with (
            mock.patch.object(sc, "recorded_serial", return_value="c2aa50ba"),
            mock.patch.object(sc, "find_screen_port", side_effect=RuntimeError("not parked")),
            mock.patch.object(sc, "fastboot_ready", return_value=True),
            mock.patch.object(sc, "send_command", side_effect=["OFF", "OFF"]),
            mock.patch.object(Path, "is_file", return_value=True),
            mock.patch("subprocess.run") as run_mock,
        ):
            self.assertEqual(sc.cmd_park(10.0), 0)
            self.assertEqual(run_mock.call_count, 2)
            self.assertIn("sha256sum", run_mock.call_args_list[0].args[0])
            boot_cmd = run_mock.call_args_list[1].args[0]
            self.assertIn("fastboot", boot_cmd)
            self.assertIn("boot", boot_cmd)
            self.assertNotIn("flash", boot_cmd)

    def test_fastboot_wake_from_parked(self) -> None:
        with (
            mock.patch.object(sc, "recorded_serial", return_value="c2aa50ba"),
            mock.patch.object(sc, "fastboot_ready", side_effect=[False, False, True]),
            mock.patch.object(sc, "find_acm_by_serial", side_effect=RuntimeError("no ui")),
            mock.patch.object(sc, "send_command", return_value="FASTBOOT") as send_mock,
            mock.patch("time.sleep"),
        ):
            self.assertEqual(sc.cmd_fastboot(5.0), 0)
            send_mock.assert_called_once_with("FASTBOOT", wait_s=5.0)

    def test_fastboot_wake_from_ui(self) -> None:
        with (
            mock.patch.object(sc, "recorded_serial", return_value="c2aa50ba"),
            mock.patch.object(sc, "fastboot_ready", side_effect=[False, True]),
            mock.patch.object(sc, "find_acm_by_serial", return_value=("1-7.2.1", Path("/dev/ttyACM0"))),
            mock.patch.object(sc, "send_ui_fastboot", return_value="FASTBOOT") as ui_mock,
            mock.patch.object(sc, "send_command") as scr_mock,
            mock.patch("time.sleep"),
        ):
            self.assertEqual(sc.cmd_fastboot(5.0), 0)
            ui_mock.assert_called_once_with(wait_s=5.0)
            scr_mock.assert_not_called()

    def test_ram_trial_auto_park_preserves_failure_exit_code(self) -> None:
        script = (Path(__file__).resolve().parent / "ram-trial.sh").read_text()
        self.assertIn("screen-control.py fastboot", script)
        self.assertIn("screen-control.py park", script)
        self.assertIn('AUTO_PARK:-1', script)
        self.assertLess(script.index("screen-control.py park"), script.index('exit "$cap_rc"'))


if __name__ == "__main__":
    unittest.main()
