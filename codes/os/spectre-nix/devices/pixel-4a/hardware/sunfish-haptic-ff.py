#!/usr/bin/python3
"""Expose the DRV2624 as a uinput force-feedback device for hfd-service.

hfd-service picks the first evdev node advertising FF_RUMBLE, uploads one
rumble effect and toggles it with EV_FF play/stop. This daemon creates that
node with uinput and translates play/stop into DRV2624 RTP on Sunfish I2C9.
The original bridge credits codes/mamal/deploy/mamal-haptic. See the
Sunfish source audit for the public DRV2624 and board references.
No kernel DT node or drv260x binding is involved.
"""
import fcntl
import os
from pathlib import Path
import select
import signal
import struct
import sys
import time

SYS = Path("/sys")
I2C_DEV = os.environ.get("SUNFISH_HAPTIC_I2C")
I2C_SLAVE, ADDR = 0x0703, 0x5A
GPIO_CHIP = os.environ.get("SUNFISH_HAPTIC_GPIOCHIP")
GPIO_LINE = 11
GPIO_V2_GET_LINE = 0xC250B407
MIN_AMP = max(1, min(127, int(os.environ.get("SUNFISH_HAPTIC_MIN_AMP", "22"))))
MAX_AMP = max(MIN_AMP, min(127, int(os.environ.get("SUNFISH_HAPTIC_MAX_AMP", "45"))))
MAX_RUN_MS = 5000

REG_ID, REG_MODE, REG_CTL1, REG_CTL2 = 0x00, 0x07, 0x08, 0x0D
REG_GO, REG_RTP = 0x0C, 0x0E
REG_OD, REG_DRIVE = 0x20, 0x27
REG_SHAPE, REG_OLH, REG_OLL = 0x2C, 0x2E, 0x2F
MODE_RTP_INT = 0x08

EV_FF, EV_UINPUT = 0x15, 0x0101
UI_FF_UPLOAD, UI_FF_ERASE = 1, 2
FF_RUMBLE, FF_GAIN = 0x50, 0x60
BUS_VIRTUAL = 0x06
EVENT_FMT = "<qqHHi"
EVENT_SIZE = struct.calcsize(EVENT_FMT)
FF_EFFECT_SIZE = 48
UPLOAD_SIZE = 8 + 2 * FF_EFFECT_SIZE
ERASE_SIZE = 12
SETUP_SIZE = 8 + 80 + 4


def ioc(direction, nr, size):
    return (direction << 30) | (size << 16) | (ord("U") << 8) | nr


UI_DEV_CREATE = ioc(0, 1, 0)
UI_DEV_DESTROY = ioc(0, 2, 0)
UI_DEV_SETUP = ioc(1, 3, SETUP_SIZE)
UI_SET_EVBIT = ioc(1, 100, 4)
UI_SET_FFBIT = ioc(1, 107, 4)
UI_BEGIN_FF_UPLOAD = ioc(3, 200, UPLOAD_SIZE)
UI_END_FF_UPLOAD = ioc(1, 201, UPLOAD_SIZE)
UI_BEGIN_FF_ERASE = ioc(3, 202, ERASE_SIZE)
UI_END_FF_ERASE = ioc(1, 203, ERASE_SIZE)


def log(msg):
    print(msg, flush=True)


def controllers():
    dt = SYS / "firmware/devicetree/base"
    if b"google,sunfish" not in (dt / "compatible").read_bytes().split(b"\0"):
        raise RuntimeError("expected a Sunfish device tree")

    def find(pattern, link, expected):
        target = (dt / expected).resolve(strict=True)
        matches = [node for node in SYS.glob(pattern)
                   if (node / link).resolve() == target]
        if len(matches) != 1:
            raise RuntimeError(f"expected one controller for {expected}")
        return matches[0]

    return (find("class/i2c-dev/i2c-*", "device/of_node", "soc@0/geniqup@ac0000/i2c@a8c000"),
            find("bus/gpio/devices/gpiochip*", "of_node", "soc@0/pinctrl@3500000"))


def open_controller(node, override, flags):
    fd = os.open(override or "/dev/" + node.name, flags)
    try:
        dev = os.fstat(fd).st_rdev
        if (node / "dev").read_text().strip() != f"{os.major(dev)}:{os.minor(dev)}":
            raise RuntimeError(f"device does not match {node.name}")
        return fd
    except BaseException:
        os.close(fd)
        raise


def gpio_high(node):
    req = bytearray(592)
    struct.pack_into("I", req, 0, GPIO_LINE)
    req[256:288] = b"sunfish-haptic-ff".ljust(32, b"\0")
    struct.pack_into("Q", req, 288, (1 << 3) | (1 << 10))
    struct.pack_into("I", req, 296, 1)
    struct.pack_into("I", req, 320, 2)
    struct.pack_into("Q", req, 328, 1)
    struct.pack_into("Q", req, 336, 1)
    struct.pack_into("I", req, 560, 1)
    cfd = open_controller(node, GPIO_CHIP, os.O_RDONLY)
    try:
        fcntl.ioctl(cfd, GPIO_V2_GET_LINE, req)
    finally:
        os.close(cfd)
    h = struct.unpack_from("i", req, 588)[0]
    if h < 0:
        raise RuntimeError("gpio line %d request failed" % GPIO_LINE)
    return h


class Drv2624:
    def __init__(self):
        adapter, chip_node = controllers()
        self.fd = open_controller(adapter, I2C_DEV, os.O_RDWR)
        self.gpio = None
        try:
            fcntl.ioctl(self.fd, I2C_SLAVE, ADDR)
            self.gpio = gpio_high(chip_node)
            time.sleep(0.02)
            chip = self.rd(REG_ID)
            if chip & 0xF0:
                raise RuntimeError("not a DRV2624 at %s 0x%02x: id 0x%02x" % (adapter.name, ADDR, chip))
            self.wr(REG_CTL1, 0xD8)
            self.wr(REG_OD, 161)
            self.wr(REG_DRIVE, 24)
            self.wr(REG_SHAPE, 1)
            self.wr(REG_OLH, 1)
            self.wr(REG_OLL, 6)
            self.wr(REG_CTL2, self.rd(REG_CTL2) | 0x20)
            self.wr(REG_MODE, MODE_RTP_INT)
            self.wr(REG_RTP, 0)
            self.wr(REG_GO, 0)
        except BaseException:
            os.close(self.fd)
            if self.gpio is not None:
                os.close(self.gpio)
            raise
        log("DRV2624 ready, chip id 0x%02x" % chip)

    def wr(self, r, v):
        if os.write(self.fd, bytes([r & 0xFF, v & 0xFF])) != 2:
            raise OSError("short DRV2624 register write")

    def rd(self, r):
        if os.write(self.fd, bytes([r & 0xFF])) != 1:
            raise OSError("short DRV2624 register selection")
        b = os.read(self.fd, 1)
        if not b:
            raise RuntimeError("i2c read failed")
        return b[0]

    def start(self, amp):
        self.wr(REG_MODE, MODE_RTP_INT)
        self.set_amplitude(amp)
        self.wr(REG_GO, 1)

    def set_amplitude(self, amp):
        self.wr(REG_RTP, max(1, min(127, amp)))

    def stop(self):
        self.wr(REG_GO, 0)
        self.wr(REG_RTP, 0)

    def close(self):
        try:
            self.stop()
        except OSError:
            pass
        os.close(self.fd)
        os.close(self.gpio)


class FfDevice:
    def __init__(self):
        self.fd = os.open("/dev/uinput", os.O_RDWR | os.O_NONBLOCK)
        try:
            fcntl.ioctl(self.fd, UI_SET_EVBIT, EV_FF)
            fcntl.ioctl(self.fd, UI_SET_FFBIT, FF_RUMBLE)
            fcntl.ioctl(self.fd, UI_SET_FFBIT, FF_GAIN)
            setup = struct.pack("<HHHH80sI", BUS_VIRTUAL, 0x1D91, 0x2624, 1, b"sunfish-drv2624-vibrator", 4)
            fcntl.ioctl(self.fd, UI_DEV_SETUP, setup)
            fcntl.ioctl(self.fd, UI_DEV_CREATE)
        except BaseException:
            os.close(self.fd)
            raise
        self.effects = {}
        self.gain = 0xFFFF
        log("uinput FF device created")

    def read_events(self):
        try:
            data = os.read(self.fd, EVENT_SIZE * 16)
        except BlockingIOError:
            return []
        return [struct.unpack_from(EVENT_FMT, data, i) for i in range(0, len(data) - len(data) % EVENT_SIZE, EVENT_SIZE)]

    def handle_upload(self, request_id):
        buf = bytearray(UPLOAD_SIZE)
        struct.pack_into("<I", buf, 0, request_id)
        fcntl.ioctl(self.fd, UI_BEGIN_FF_UPLOAD, buf)
        etype, eid = struct.unpack_from("<Hh", buf, 8)
        length, delay = struct.unpack_from("<HH", buf, 8 + 10)
        strong, weak = struct.unpack_from("<HH", buf, 8 + 16)
        if etype == FF_RUMBLE:
            self.effects[eid] = (strong, weak, length, delay)
            struct.pack_into("<i", buf, 4, 0)
            log("effect %d uploaded: strong 0x%04x weak 0x%04x length %d ms" % (eid, strong, weak, length))
        else:
            struct.pack_into("<i", buf, 4, -22)
            log("effect type 0x%02x rejected" % etype)
        fcntl.ioctl(self.fd, UI_END_FF_UPLOAD, buf)

    def handle_erase(self, request_id):
        buf = bytearray(ERASE_SIZE)
        struct.pack_into("<I", buf, 0, request_id)
        fcntl.ioctl(self.fd, UI_BEGIN_FF_ERASE, buf)
        eid = struct.unpack_from("<I", buf, 8)[0]
        self.effects.pop(eid, None)
        struct.pack_into("<i", buf, 4, 0)
        fcntl.ioctl(self.fd, UI_END_FF_ERASE, buf)
        log("effect %d erased" % eid)
        return eid

    def close(self):
        try:
            fcntl.ioctl(self.fd, UI_DEV_DESTROY)
        finally:
            os.close(self.fd)


def amplitude(strong, weak, gain):
    magnitude = max(strong, weak // 2) * gain // 0xFFFF
    if magnitude == 0:
        return 0
    return MIN_AMP + (MAX_AMP - MIN_AMP) * magnitude // 0xFFFF


class Playback:
    """Schedule one effect at a time on the single RTP output."""

    def __init__(self, motor):
        self.motor = motor
        self.code = None
        self.deadline = None
        self.active = False

    def stop(self):
        if self.active:
            self.motor.stop()
        self.active = False
        self.code = self.deadline = None

    def play(self, code, count, effect, gain):
        strong, weak, length, delay = effect
        amp = amplitude(strong, weak, gain)
        if count <= 0 or not amp:
            if code == self.code:
                self.stop()
            return

        self.stop()
        self.code = code
        self.strong, self.weak = strong, weak
        self.amp = amp
        self.delay = delay / 1000
        self.remaining = count
        self.duration = (length or MAX_RUN_MS) / 1000
        # Adjacent identical pulses need no extra I2C stop/start writes.
        if not delay:
            self.duration *= count
            self.remaining = 1
        self.deadline = time.clock_gettime(time.CLOCK_BOOTTIME) + self.delay
        self.limit = self.deadline + MAX_RUN_MS / 1000
        if not delay:
            self.advance()

    def set_gain(self, gain):
        if self.code is None:
            return
        amp = amplitude(self.strong, self.weak, gain)
        if not amp:
            self.stop()
        elif amp != self.amp:
            self.amp = amp
            # Keep the original deadline and never re-drive an expired pulse.
            if self.active and time.clock_gettime(time.CLOCK_BOOTTIME) < self.deadline:
                self.motor.set_amplitude(amp)

    def advance(self):
        now = time.clock_gettime(time.CLOCK_BOOTTIME)
        if self.deadline is None or now < self.deadline:
            return
        # Discard a delayed start or repeat if its whole pulse was missed.
        next_start = self.deadline + (self.delay if self.active else 0)
        if now >= self.limit or now >= next_start + self.duration:
            self.stop()
        elif self.active:
            self.stop_pulse(self.deadline)
        else:
            self.motor.start(self.amp)
            self.active = True
            self.remaining -= 1
            self.deadline = min(self.deadline + self.duration, self.limit)

    def stop_pulse(self, now):
        if not self.remaining or now + self.delay >= self.limit:
            self.stop()
            return
        self.motor.stop()
        self.active = False
        self.deadline = now + self.delay


def wait_for_events(fd, deadline):
    if deadline is None:
        return bool(select.select([fd], [], [])[0])

    # Relative select timeouts pause in suspend. A boottime timer expires
    # across sleep and is readable on resume without waking the phone.
    timer = os.timerfd_create(time.CLOCK_BOOTTIME)
    try:
        os.timerfd_settime(timer, flags=os.TFD_TIMER_ABSTIME, initial=deadline)
        return fd in select.select([fd, timer], [], [])[0]
    finally:
        os.close(timer)


def serve(motor, dev):
    playback = Playback(motor)
    while True:
        ready = wait_for_events(dev.fd, playback.deadline)
        # Process queued cancellations before starting a delayed pulse.
        for _, _, etype, code, value in dev.read_events() if ready else ():
            if etype == EV_UINPUT and code == UI_FF_UPLOAD:
                dev.handle_upload(value)
            elif etype == EV_UINPUT and code == UI_FF_ERASE:
                if dev.handle_erase(value) == playback.code:
                    playback.stop()
            elif etype == EV_FF and code == FF_GAIN:
                dev.gain = max(0, min(0xFFFF, value))
                playback.set_gain(dev.gain)
            elif etype == EV_FF and code in dev.effects:
                playback.play(code, value, dev.effects[code], dev.gain)
        playback.advance()


def terminate(_signum, _frame):
    raise SystemExit(0)


def main():
    if os.geteuid() != 0:
        log("run as root")
        return 1
    signal.signal(signal.SIGTERM, terminate)
    motor = Drv2624()
    try:
        dev = FfDevice()
        try:
            serve(motor, dev)
        finally:
            dev.close()
    finally:
        motor.close()


if __name__ == "__main__":
    sys.exit(main())
