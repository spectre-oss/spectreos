# SPDX-License-Identifier: GPL-2.0-only
import runpy
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/probe-sunfish-display.py"
snapshot = runpy.run_path(str(SCRIPT))["snapshot"]


class SunfishDisplay(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.board = self.root / "firmware/devicetree/base/compatible"
        self.board.parent.mkdir(parents=True)
        self.board.write_bytes(b"google,sunfish\0qcom,sm7150\0")

    def test_requires_exact_board(self):
        self.board.write_bytes(b"google,sunfish-other\0")
        with self.assertRaises(SystemExit):
            snapshot(self.root)
        self.board.unlink()
        with self.assertRaises(SystemExit):
            snapshot(self.root)

    def test_missing_devices(self):
        self.assertEqual(snapshot(self.root)["dsi"], {})

    def test_bound_panel_and_partial_backlight(self):
        panel = self.root / "bus/mipi-dsi/devices/dsi.0"
        (panel / "of_node").mkdir(parents=True)
        (panel / "of_node/compatible").write_bytes(
            b"google,ams581vf01-sunfish\0samsung,ams581vf01\0")
        driver = self.root / "panel-samsung-ams581vf01"
        driver.mkdir()
        (panel / "driver").symlink_to(driver)
        bl = self.root / "class/backlight/dsi.0"
        bl.mkdir(parents=True)
        (bl / "device").symlink_to(panel)
        (bl / "max_brightness").write_text("1023\n")
        con = self.root / "class/drm/card1-DSI-1"
        con.mkdir(parents=True)
        (con / "modes").write_text("1080x2340\n")
        drm = self.root / "kernel/debug/dri/1"
        drm.mkdir(parents=True)
        (drm / "state").write_text("crtc[1]: crtc-0\n\tactive=1\n\tmode: 1080x2340 60\nplane[1]\n")
        report = snapshot(self.root)
        self.assertEqual(report["drm_state"]["1"],
                         ["crtc[1]: crtc-0", "active=1", "mode: 1080x2340 60"])
        self.assertEqual(report["dsi"]["dsi.0"]["driver"], driver.name)
        self.assertEqual(report["dsi"]["dsi.0"]["compatible"][1], "samsung,ams581vf01")
        self.assertEqual(report["connectors"][con.name]["modes"], "1080x2340")
        values = report["backlights"][bl.name]
        self.assertEqual(values["parent"], panel.name)
        self.assertEqual(values["max_brightness"], "1023")
        self.assertIn("error", values["actual_brightness"])
