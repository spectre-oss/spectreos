"""Offline regression checks for the Sunfish hardware sampler."""
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

sampler = runpy.run_path(str(Path(__file__).resolve().parents[1] /
                             "scripts/check-sunfish-live.py"))
namespace = sampler["main"].__globals__


class TestLive(unittest.TestCase):
    def test_activity_excludes_idle_wait_and_guest(self):
        raw = """cpu3 1 2 3 400 500 6 7 8 9 10
rtc 10
uptime 12.90 40
freq policy0 1708800
temp thermal_zone2 cpu1-thermal 32500
idle cpu3 13
residency policy0 300000 50"""
        with patch.dict(namespace, run=lambda cmd: raw):
            result = sampler["sample"]()
        self.assertEqual(result["cpu3"], 27)
        self.assertEqual(result["temp"], {"thermal_zone2 cpu1-thermal": 32500})
        self.assertEqual(result["residency"], {"policy0 300000": 50})
        self.assertEqual(result["uptime"], 12.9)

    def test_reject_other_boards(self):
        with patch.dict(namespace, run=lambda cmd: "another phone"):
            with self.assertRaises(SystemExit):
                sampler["main"]()

    def test_reject_unexpected_storage(self):
        for devices in ["ram0 sda", "ram0 mmcblk0", "ram0 ramdisk", ""]:
            with self.subTest(devices=devices):
                replies = iter(["Google Pixel 4a\0", "kernel sunfish-lab\nblocks "+devices])
                with patch.dict(namespace, run=lambda cmd: next(replies)):
                    with self.assertRaises(SystemExit):
                        sampler["main"]()


if __name__ == "__main__":
    unittest.main()
