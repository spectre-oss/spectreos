# SPDX-License-Identifier: MIT
import io
import os
from pathlib import Path
import runpy
import tempfile
import time
import tty
import unittest
from unittest.mock import patch

CAP = runpy.run_path(str(Path(__file__).resolve().parents[1] /
                         "scripts/capture-sunfish-display.py"))
FRAME = b"SUNFISH_DISPLAY_BEGIN\n7.4.0-rc4-sm7150\nbrightness=0\nSUNFISH_DISPLAY_END\n"


class CaptureTest(unittest.TestCase):
    def test_stage_markers(self):
        with tempfile.TemporaryDirectory() as tmp:
            device = Path(tmp)
            stage = CAP["port_state"]
            self.assertEqual(stage(device), "USB descriptors unavailable")
            for key, value in CAP["IDENTITY"].items():
                (device / key).write_text(value)
            self.assertEqual(stage(device), "Linux display gadget")
            (device / "product").write_text("Sunfish before Linux")
            self.assertEqual(stage(device), "USB 18d1:4ee7 without recognized marker")
            (device / "serial").write_text("sunfish-lab")
            self.assertEqual(stage(device), "before sunfish_ram")
            (device / "product").write_text("Sunfish command returned")
            self.assertEqual(stage(device), "sunfish_ram returned")
            (device / "idProduct").write_text("0000")
            self.assertEqual(stage(device), "other USB identity")

    def test_companion_requires_reciprocal_root_port(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            a = root / "2-0:1.0/usb2-port5"
            b = root / "1-0:1.0/usb1-port9"
            a.mkdir(parents=True)
            b.mkdir(parents=True)
            ports = CAP["socket_ports"]
            self.assertEqual(ports("2-5", root), {"2-5"})
            (a / "peer").symlink_to(b)
            self.assertEqual(ports("2-5", root), {"2-5"})
            (b / "peer").symlink_to(a)
            self.assertEqual(ports("2-5", root), {"2-5", "1-9"})
            self.assertEqual(ports("1-9", root), {"2-5", "1-9"})
            self.assertEqual(ports("2-5.3", root), {"2-5.3"})

    def test_identity(self):
        with tempfile.TemporaryDirectory() as tmp:
            port = Path(tmp) / "1-3.2"
            node = port / "interface/ttyACM0"
            (node / "device").mkdir(parents=True)
            for key, value in CAP["IDENTITY"].items():
                (port / key).write_text(value + "\n")
            self.assertTrue(CAP["matches"](node, port.name))
            self.assertFalse(CAP["matches"](node, "1-4"))
            number = node / "device/bInterfaceNumber"
            number.write_text("02\n")
            self.assertFalse(CAP["matches"](node, port.name))
            number.write_text("00\n")
            self.assertTrue(CAP["matches"](node, port.name))
            (port / "serial").write_text("nfcprobe")
            self.assertFalse(CAP["matches"](node, port.name))

    def test_acm_pty(self):
        master, slave = os.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)
        tty.setraw(slave)
        os.write(master, FRAME.replace(b"\n", b"\r\n"))
        self.assertEqual(CAP["receive"](slave, time.monotonic() + 1), FRAME.decode())
        with self.assertRaises(TimeoutError):
            CAP["receive"](slave, time.monotonic())

    def test_reject_incomplete_oversize_or_injected(self):
        for data in (FRAME[:-4], b"x" * CAP["LIMIT"], b"log\n" + FRAME,
                     FRAME.replace(b"0", b"\x1b"), FRAME + FRAME):
            with tempfile.TemporaryFile() as f:
                f.write(data)
                f.seek(0)
                with self.assertRaises(ValueError):
                    CAP["receive"](f.fileno(), time.monotonic() + 1)

    def test_partial_enumeration_is_private(self):
        with tempfile.TemporaryDirectory() as tmp:
            device = Path(tmp) / "2-5"
            stage = CAP["port_state"]
            self.assertEqual(stage(device), "disconnected")
            device.mkdir()
            (device / "idVendor").write_text("18d1")
            (device / "idProduct").write_text("4ee7")
            self.assertEqual(stage(device), "USB descriptors unavailable")
            (device / "serial").write_text("private")
            (device / "product").write_text("private")
            self.assertEqual(stage(device), "USB 18d1:4ee7 without recognized marker")

    def test_access_failures_and_identity_mismatch(self):
        capture = CAP["capture"]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            port = root / "2-5"
            node = root / "ttyACM0"
            node.mkdir()
            (port / "interface").mkdir(parents=True)
            (node / "device").symlink_to(port / "interface")
            for key, value in CAP["IDENTITY"].items():
                (port / key).write_text(value)
            for error, message in [(PermissionError(), "access denied"),
                                   (FileNotFoundError(), "node missing")]:
                with self.subTest(message=message):
                    log = io.StringIO()
                    with patch.dict(capture.__globals__, Path=lambda _: root,
                                    socket_ports=lambda p: {p}), \
                            patch("time.monotonic", side_effect=range(0, 100, 5)), \
                            patch("time.sleep"), patch("sys.stderr", log), \
                            patch("os.open", side_effect=error) as opened:
                        with self.assertRaisesRegex(TimeoutError, message):
                            capture("2-5")
                        self.assertGreater(opened.call_count, 1)
                        self.assertEqual(log.getvalue().count(message), 1)
                        self.assertNotIn("displayprobe", log.getvalue())
            (port / "serial").write_text("private")
            with patch.dict(capture.__globals__, Path=lambda _: root,
                            socket_ports=lambda p: {p}), \
                    patch("time.monotonic", side_effect=range(0, 100, 5)), \
                    patch("time.sleep"), patch("sys.stderr", io.StringIO()) as log, \
                    patch("os.open") as opened:
                with self.assertRaisesRegex(TimeoutError, "without a confirmed"):
                    capture("2-5")
                opened.assert_not_called()
                self.assertNotIn("private", log.getvalue())

    def test_reject_invalid_port(self):
        with self.assertRaisesRegex(ValueError, "topology"):
            CAP["capture"]("../2-5")

    def test_marker_disconnect_then_display_on_peer(self):
        capture = CAP["capture"]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            marker = root / "2-5"
            marker.mkdir()
            for key, value in dict(CAP["IDENTITY"], product="Sunfish before Linux",
                                   serial="sunfish-lab").items():
                (marker / key).write_text(value)
            master, slave = os.openpty()
            self.addCleanup(os.close, master)
            self.addCleanup(os.close, slave)
            tty.setraw(slave)
            dev = os.fstat(slave).st_rdev
            os.write(master, FRAME)

            def advance():
                marker.rename(root / "removed")
                yield
                port = root / "1-5"
                (port / "interface").mkdir(parents=True)
                for key, value in CAP["IDENTITY"].items():
                    (port / key).write_text(value)
                node = root / "ttyACM0"
                node.mkdir()
                (node / "device").symlink_to(port / "interface")
                (node / "dev").write_text(f"{os.major(dev)}:{os.minor(dev)}")
                yield

            events = advance()
            with patch.dict(capture.__globals__, Path=lambda _: root,
                            socket_ports=lambda p: {p, "1-5"}), \
                    patch("time.sleep", side_effect=lambda _: next(events)), \
                    patch("sys.stderr", io.StringIO()) as log, \
                    patch("os.open", side_effect=lambda *args: os.dup(slave)) as opened:
                self.assertEqual(capture("2-5"), FRAME.decode())
                opened.assert_called_once()
            output = log.getvalue()
            self.assertLess(output.index("2-5 before sunfish_ram"),
                            output.index("2-5 disconnected"))
            self.assertLess(output.index("2-5 disconnected"),
                            output.index("1-5 Linux display gadget ACM opened"))

    def test_transfer_watcher_only_reads_descriptors(self):
        watch = CAP["watch_transfer"]
        with patch.dict(watch.__globals__, socket_ports=lambda p: {p},
                        port_state=lambda _: "before sunfish_ram"), \
                patch("select.select", side_effect=[([], [], []), ([1], [], [])]), \
                patch("sys.stdout", io.StringIO()) as handshake, \
                patch("sys.stderr", io.StringIO()) as log, patch("os.open") as opened:
            watch("2-5")
            self.assertEqual(handshake.getvalue(), "READY\n")
            self.assertEqual(log.getvalue().count("before sunfish_ram"), 1)
            opened.assert_not_called()
