"""Exercise the Pixel rumble bridge without GPIO, I2C or uinput devices."""
import importlib.util
import os
import time
from pathlib import Path
import struct
import unittest
from unittest.mock import Mock, patch

SCRIPT = Path(__file__).resolve().parents[1] / "devices/pixel-4a/hardware/sunfish-haptic-ff.py"
spec = importlib.util.spec_from_file_location("sunfish_ff", SCRIPT)
ff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ff)


class Rumble(unittest.TestCase):
    def setUp(self):
        self.dev = ff.FfDevice.__new__(ff.FfDevice)
        self.dev.fd = 42
        self.dev.effects = {}
        self.dev.gain = 65535
        self.motor = Mock()
        self.now = 0
        self.events = []
        self.motor.start.side_effect = lambda amp: self.events.append((self.now, amp))
        self.motor.set_amplitude.side_effect = self.motor.start.side_effect
        self.motor.stop.side_effect = lambda: self.events.append((self.now, 0))

    def play(self, count, length, delay=0, cancel=None):
        def ioctl(fd, op, buf):
            if op == ff.UI_BEGIN_FF_UPLOAD:
                struct.pack_into("<Hh", buf, 8, ff.FF_RUMBLE, 2)
                struct.pack_into("<HH", buf, 18, length, delay)
                struct.pack_into("<HH", buf, 24, 65535, 0)
            elif op == ff.UI_BEGIN_FF_ERASE:
                struct.pack_into("<I", buf, 8, 2)

        queue = [(0, [(0, 0, ff.EV_UINPUT, ff.UI_FF_UPLOAD, 0),
                      (0, 0, ff.EV_FF, 2, count)])]
        if cancel:
            queue.append((5, [(0, 0, *cancel)]))

        def wait(fd, deadline):
            if deadline is None and not queue:
                raise StopIteration
            expiry = None if deadline is None else round(deadline * 1000)
            if queue and (expiry is None or queue[0][0] <= expiry):
                self.now, batch = queue.pop(0)
                self.dev.read_events = lambda: batch
                return True
            self.now = expiry
            self.assertLess(self.now, 6000)
            return False

        with patch.object(ff.fcntl, "ioctl", ioctl), patch.object(ff, "log"), \
                patch.object(ff.time, "clock_gettime", lambda _: self.now / 1000), \
                patch.object(ff, "wait_for_events", wait), self.assertRaises(StopIteration):
            ff.serve(self.motor, self.dev)
        return self.events

    def test_delay_and_repeats(self):
        self.assertEqual(self.play(2, 20, 10),
                         [(10, ff.MAX_AMP), (30, 0), (40, ff.MAX_AMP), (60, 0)])

    def test_cancel_pending(self):
        self.assertEqual(self.play(2, 20, 10, (ff.EV_FF, 2, 0)), [])

    def test_contiguous_repeats(self):
        self.assertEqual(self.play(3, 20), [(0, ff.MAX_AMP), (60, 0)])

    def test_stop_active(self):
        self.assertEqual(self.play(2, 20, 0, (ff.EV_FF, 2, 0)),
                         [(0, ff.MAX_AMP), (5, 0)])

    def test_erase_active(self):
        self.assertEqual(self.play(3, 20, 0, (ff.EV_UINPUT, ff.UI_FF_ERASE, 1)),
                         [(0, ff.MAX_AMP), (5, 0)])

    def test_zero_gain(self):
        self.assertEqual(self.play(2, 20, 0, (ff.EV_FF, ff.FF_GAIN, 0)),
                         [(0, ff.MAX_AMP), (5, 0)])

    def test_gain_while_active(self):
        half = ff.amplitude(65535, 0, 32768)
        self.assertEqual(self.play(2, 20, 0, (ff.EV_FF, ff.FF_GAIN, 32768)),
                         [(0, ff.MAX_AMP), (5, half), (40, 0)])
        self.motor.start.assert_called_once()

    def test_gain_before_delayed_repeat(self):
        half = ff.amplitude(65535, 0, 32768)
        self.assertEqual(self.play(2, 20, 10, (ff.EV_FF, ff.FF_GAIN, 32768)),
                         [(10, half), (30, 0), (40, half), (60, 0)])
        self.motor.set_amplitude.assert_not_called()

    def test_gain_writes_only_rtp_and_skips_expired_pulse(self):
        motor = ff.Drv2624.__new__(ff.Drv2624)
        motor.wr = Mock()
        playback = ff.Playback(motor)
        with patch.object(ff.time, "clock_gettime", side_effect=lambda _: self.now / 1000):
            playback.play(2, 1, (0, 65535, 20, 0), 65535)
            motor.wr.reset_mock()
            self.now = 5
            playback.set_gain(32768)
            playback.set_gain(32768)
            self.now = 20
            playback.set_gain(65535)
            motor.wr.assert_called_once_with(ff.REG_RTP, ff.amplitude(0, 65535, 32768))
            playback.advance()
            self.assertIsNone(playback.deadline)
            self.assertEqual([c.args for c in motor.wr.call_args_list[1:]],
                             [(ff.REG_GO, 0), (ff.REG_RTP, 0)])

    def test_watchdog(self):
        self.assertEqual(self.play(999999, 3000), [(0, ff.MAX_AMP), (ff.MAX_RUN_MS, 0)])

    def test_zero_length(self):
        self.assertEqual(self.play(1, 0), [(0, ff.MAX_AMP), (ff.MAX_RUN_MS, 0)])


    def test_timer_and_queued_cancellation(self):
        reader, writer = os.pipe()
        self.addCleanup(os.close, reader)
        self.addCleanup(os.close, writer)
        expired = time.clock_gettime(time.CLOCK_BOOTTIME) - 0.001
        self.assertFalse(ff.wait_for_events(reader, expired))
        os.write(writer, b"stop")
        self.assertTrue(ff.wait_for_events(reader, expired))
        self.assertTrue(ff.wait_for_events(reader, None))

    def test_suspend_before_delayed_start(self):
        playback = ff.Playback(self.motor)
        with patch.object(ff.time, "clock_gettime", side_effect=lambda _: self.now / 1000), \
                patch.object(ff.time, "monotonic", side_effect=lambda: self.now / 1000):
            playback.play(2, 3, (65535, 0, 20, 10), 65535)
            self.now = 500
            playback.advance()
            self.assertEqual(self.events, [])
            self.assertIsNone(playback.deadline)

    def test_suspend_during_repeated_pulse(self):
        playback = ff.Playback(self.motor)
        with patch.object(ff.time, "clock_gettime", side_effect=lambda _: self.now / 1000), \
                patch.object(ff.time, "monotonic", side_effect=lambda: self.now / 1000):
            playback.play(2, 3, (65535, 0, 20, 10), 65535)
            self.now = 10
            playback.advance()
            self.now = 500
            playback.advance()
            self.assertIsNone(playback.deadline)
            self.assertEqual(self.events, [(10, ff.MAX_AMP), (500, 0)])


class ControllerIdentity(unittest.TestCase):
    def setUp(self):
        import tempfile
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        patcher = patch.object(ff, "SYS", self.root)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.dt = self.root / "firmware/devicetree/base"
        self.tlmm = self.dt / "soc@0/pinctrl@3500000"
        self.bus = self.dt / "soc@0/geniqup@ac0000/i2c@a8c000"
        self.tlmm.mkdir(parents=True)
        self.bus.mkdir(parents=True)
        (self.dt / "compatible").write_bytes(b"google,sunfish\0qcom,sm7150\0")
        self.adapter = self.root / "class/i2c-dev/i2c-12"
        (self.adapter / "device").mkdir(parents=True)
        (self.adapter / "device/of_node").symlink_to(self.bus)
        self.gpio = self.root / "bus/gpio/devices/gpiochip7"
        self.gpio.mkdir(parents=True)
        (self.gpio / "of_node").symlink_to(self.tlmm)
        (self.gpio / "dev").write_text("254:7\n")
        wrong = self.gpio.with_name("gpiochip2")
        wrong.mkdir()
        (wrong / "of_node").symlink_to(self.dt)

    def test_controller_renumbering(self):
        self.assertEqual(ff.controllers(), (self.adapter, self.gpio))

    def test_duplicate_or_missing_controller(self):
        with patch.object(ff.os, "open") as op:
            (self.gpio / "of_node").unlink()
            with self.assertRaises(RuntimeError):
                ff.Drv2624()
            for node in (self.gpio, self.gpio.with_name("gpiochip8")):
                node.mkdir(exist_ok=True)
                (node / "of_node").symlink_to(self.tlmm)
            with self.assertRaises(RuntimeError):
                ff.Drv2624()
            op.assert_not_called()

    def test_wrong_board(self):
        (self.dt / "compatible").write_bytes(b"google,sunfish-other\0")
        with self.assertRaises(RuntimeError):
            ff.controllers()

    def test_wrong_override_closed_before_gpio(self):
        with patch.object(ff.os, "open", return_value=8), patch.object(ff.os, "close") as close, \
                patch.object(ff.os, "fstat", return_value=Mock(st_rdev=ff.os.makedev(254, 2))), \
                patch.object(ff.fcntl, "ioctl") as ioctl, self.assertRaises(RuntimeError):
            ff.gpio_high(self.gpio)
        ioctl.assert_not_called()
        close.assert_called_once_with(8)

    def test_adapter_busy_never_requests_gpio(self):
        with patch.object(ff, "open_controller", return_value=7), \
                patch.object(ff.fcntl, "ioctl", side_effect=OSError), \
                patch.object(ff, "gpio_high") as gpio, patch.object(ff.os, "close") as close, \
                self.assertRaises(OSError):
            ff.Drv2624()
        gpio.assert_not_called()
        close.assert_called_once_with(7)

    def test_short_transfer(self):
        motor = ff.Drv2624.__new__(ff.Drv2624)
        motor.fd = 7
        with patch.object(ff.os, "write", return_value=1), self.assertRaises(OSError):
            motor.wr(0, 0)
        with patch.object(ff.os, "write", return_value=0), patch.object(ff.os, "read") as read, \
                self.assertRaises(OSError):
            motor.rd(0)
        read.assert_not_called()

    def test_bad_chip_releases_both_handles(self):
        with patch.object(ff, "open_controller", return_value=7), \
                patch.object(ff.fcntl, "ioctl"), patch.object(ff.time, "sleep"), \
                patch.object(ff, "gpio_high", return_value=9), patch.object(ff.os, "close") as close, \
                patch.object(ff.Drv2624, "rd", return_value=0xf0), \
                patch.object(ff.Drv2624, "wr") as write, self.assertRaises(RuntimeError):
            ff.Drv2624()
        self.assertEqual([call.args for call in close.call_args_list], [(7,), (9,)])
        write.assert_not_called()
