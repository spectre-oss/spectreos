"""Run only the read-only collector. Never execute the RAM image init."""
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
PROBE = runpy.run_path(str(ROOT / "devices/pixel-4a/firmware/nfc/build-ram-probe.py"))


class DisplayReport(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.sys = Path(tmp.name)

    def report(self, fake_log):
        script = 'sys="$1"\ndmesg() { ' + fake_log + '; }\n' + PROBE["DISPLAY_REPORT"]
        return subprocess.run(["sh", "-c", script, "report", str(self.sys)],
                              check=True, capture_output=True, text=True, timeout=5).stdout

    def test_driver_status_and_privacy(self):
        panel = self.sys / "bus/mipi-dsi/devices/host.0"
        (panel / "of_node").mkdir(parents=True)
        (panel / "of_node/compatible").write_bytes(
            b"google,ams581vf01-sunfish\0samsung,ams581vf01\0")
        (panel / "driver").symlink_to("../../drivers/panel-samsung-ams581vf01")
        touch = self.sys / "bus/i2c/devices/7-0049"
        (touch / "power").mkdir(parents=True)
        (touch / "power/wakeup").write_text("disabled\n")
        (touch / "driver").symlink_to("../../drivers/stmfts")
        bl = self.sys / "class/backlight/oled"
        bl.mkdir(parents=True)
        (bl / "max_brightness").write_text("1023\n")
        (bl / "brightness").write_text("511\n")
        (bl / "serial").write_text("private-serial")
        drm = self.sys / "kernel/debug/dri/0"
        drm.mkdir(parents=True)
        (drm / "state").write_text("  active=1\n  mode: 1080x2340 60\nprivate-plane\n")
        out = self.report("echo 'DCS on failed private-log'")
        for value in ("driver=panel-samsung-ams581vf01", "driver=stmfts",
                      "wakeup=disabled", "samsung,ams581vf01", "max_brightness=1023",
                      "mode: 1080x2340 60", "dcs_failures=1"):
            self.assertIn(value, out)
        self.assertNotIn("private", out)
        self.assertEqual((bl / "brightness").read_text(), "511\n")

    def test_absent_devices_and_denied_log(self):
        out = self.report("return 1")
        self.assertIn("panel_log=unavailable", out)
        self.assertNotIn("dcs_failures=", out)
        self.assertNotIn("device=", out)
        self.assertTrue(out.endswith("SUNFISH_DISPLAY_END\n"))

    def test_separate_probes(self):
        for name in ("INIT", "DISPLAY_INIT"):
            subprocess.run(["sh", "-n"], input=PROBE[name], text=True, check=True)
        self.assertIn("insmod", PROBE["INIT"])
        self.assertNotIn("insmod", PROBE["DISPLAY_INIT"])
        self.assertNotIn("userdata", PROBE["DISPLAY_INIT"])
        self.assertLess(PROBE["DISPLAY_INIT"].index("reboot -f"),
                        PROBE["DISPLAY_INIT"].index("usb_gadget"))

    def trace(self, lines=None):
        if lines is not None:
            (self.sys / "trace").write_text(lines)
            (self.sys / "tracing_on").write_text("1\n")
            event = self.sys / "events/firmware_request/result"
            event.mkdir(parents=True)
            (event / "enable").write_text("1\n")
        script = 'tracing="$1"\nTMPDIR="$1"\n' + PROBE["FIRMWARE_REPORT"]
        return subprocess.run(["sh", "-c", script, "test", str(self.sys)], check=True,
                              capture_output=True, text=True, timeout=5).stdout

    def test_trace_text_and_privacy(self):
        out = self.trace(
            "task-private [1] 0.1: result: name=qcom/test.mbn status=-2\n"
            "task [1] 0.2: firmware_request:result: name=test.bin status=0\n"
            "task [1] 0.3: filesystem: name=test.bin path=/lib/firmware/test.bin\n"
            "task [1] 0.4: source: name=test.bin kind=shared\n"
            "task [1] 0.5: source: name=test.bin kind=built-in\n"
            "task [1] 0.6: other_result: name=private status=1\n")
        for value in ("trace_result=1", "tracing_on=1", "status=-2", "status=0",
                      "path=/lib/firmware/test.bin", "kind=shared", "kind=built-in"):
            self.assertIn(value, out)
        self.assertNotIn("private", out)

    def test_trace_availability(self):
        self.assertIn("firmware_events=unavailable", self.trace())
        self.assertIn("firmware_events=no_matching_lines", self.trace("# empty\n"))

    def test_trace_limit(self):
        out = self.trace("result: name=a status=0\n" * 100)
        self.assertEqual(out.count("status=0"), 80)

    def test_running_board_and_storage(self):
        tree = self.sys / "firmware/devicetree/base"
        node = tree / "soc@0/ufshc@1d84000"
        node.mkdir(parents=True)
        (tree / "compatible").write_bytes(b"google,sunfish\0qcom,sm7150\0")
        (node / "status").write_bytes(b"disabled\0")
        out = self.report("return 1")
        self.assertIn("google,sunfish\nqcom,sm7150\n", out)
        self.assertIn("ufshc@1d84000=disabled\n", out)
        self.assertIn("mmc@7c4000=status_unavailable", out)

    def bind(self, during_sleep):
        script = ('g="$1"\nsleep() { echo retry; ' + during_sleep + '; }\n'
                  + PROBE["USB_BIND"].replace('/sys/class/udc', '"$g"/udc'))
        return subprocess.run(["sh", "-c", script, "test", str(self.sys)], check=True,
                              capture_output=True, text=True, timeout=5).stdout.count("retry")

    def test_late_udc_and_bound(self):
        self.assertEqual(self.bind('mkdir -p "$g/udc/test-controller"'), 1)
        self.assertEqual((self.sys / "UDC").read_text(), "test-controller\n")
        self.assertEqual(self.bind(":"), 0)

    def test_udc_absent_and_failed_write(self):
        self.assertEqual(self.bind(":"), 10)
        (self.sys / "udc/test-controller").mkdir(parents=True)
        (self.sys / "UDC").mkdir()
        self.assertEqual(self.bind('rmdir "$g/UDC"'), 1)
        for init in (PROBE["INIT"], PROBE["DISPLAY_INIT"]):
            self.assertLess(init.index("reboot -f"), init.index("for attempt"))
            self.assertTrue(init.endswith('wait "$timer"\n'))

class BootloaderReturn(unittest.TestCase):
    def test_nfc_does_not_use_display_restart_helper(self):
        with self.assertRaisesRegex(ValueError, "display diagnostic"):
            PROBE["make_initrd"](Path("unused"), {}, False, return_bootloader=True)
