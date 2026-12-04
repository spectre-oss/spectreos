#!/usr/bin/python3
"""Expose the DRV2624 as a uinput force-feedback device for hfd-service.

hfd-service picks the first evdev node advertising FF_RUMBLE, uploads one
rumble effect and toggles it with EV_FF play/stop. This daemon creates that
node with uinput and translates play/stop into DRV2624 RTP over /dev/i2c-9,
using the register sequence already proven by codes/mamal/deploy/mamal-haptic.
No kernel DT node or drv260x binding is involved.
"""
import fcntl
import os
import select
import struct
import sys
import time

I2C_DEV = os.environ.get("SUNFISH_HAPTIC_I2C", "/dev/i2c-9")
I2C_SLAVE, ADDR = 0x0703, 0x5A
GPIO_CHIP = os.environ.get("SUNFISH_HAPTIC_GPIOCHIP", "/dev/gpiochip2")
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


def gpio_high():
    req = bytearray(592)
    struct.pack_into("I", req, 0, GPIO_LINE)
    req[256:288] = b"sunfish-haptic-ff".ljust(32, b"\0")
    struct.pack_into("Q", req, 288, (1 << 3) | (1 << 10))
    struct.pack_into("I", req, 296, 1)
    struct.pack_into("I", req, 320, 2)
    struct.pack_into("Q", req, 328, 1)
    struct.pack_into("Q", req, 336, 1)
    struct.pack_into("I", req, 560, 1)
    cfd = os.open(GPIO_CHIP, os.O_RDONLY)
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
        self.gpio = gpio_high()
        time.sleep(0.02)
        self.fd = os.open(I2C_DEV, os.O_RDWR)
        fcntl.ioctl(self.fd, I2C_SLAVE, ADDR)
        chip = self.rd(REG_ID)
        if chip & 0xF0:
            raise RuntimeError("not a DRV2624 at %s 0x%02x: id 0x%02x" % (I2C_DEV, ADDR, chip))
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
        log("DRV2624 ready, chip id 0x%02x" % chip)

    def wr(self, r, v):
        os.write(self.fd, bytes([r & 0xFF, v & 0xFF]))

    def rd(self, r):
        os.write(self.fd, bytes([r & 0xFF]))
        b = os.read(self.fd, 1)
        if not b:
            raise RuntimeError("i2c read failed")
        return b[0]

    def start(self, amp):
        self.wr(REG_MODE, MODE_RTP_INT)
        self.wr(REG_RTP, max(1, min(127, amp)))
        self.wr(REG_GO, 1)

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
        fcntl.ioctl(self.fd, UI_SET_EVBIT, EV_FF)
        fcntl.ioctl(self.fd, UI_SET_FFBIT, FF_RUMBLE)
        fcntl.ioctl(self.fd, UI_SET_FFBIT, FF_GAIN)
        setup = struct.pack("<HHHH80sI", BUS_VIRTUAL, 0x1D91, 0x2624, 1, b"sunfish-drv2624-vibrator", 4)
        fcntl.ioctl(self.fd, UI_DEV_SETUP, setup)
        fcntl.ioctl(self.fd, UI_DEV_CREATE)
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
        length = struct.unpack_from("<H", buf, 8 + 10)[0]
        strong, weak = struct.unpack_from("<HH", buf, 8 + 16)
        if etype == FF_RUMBLE:
            self.effects[eid] = (strong, weak, length)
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

    def close(self):
        try:
            fcntl.ioctl(self.fd, UI_DEV_DESTROY)
        finally:
            os.close(self.fd)


def amplitude(strong, weak, gain):
    magnitude = max(strong, weak // 2) * gain // 0xFFFF
    return MIN_AMP + (MAX_AMP - MIN_AMP) * magnitude // 0xFFFF


def main():
    if os.geteuid() != 0:
        log("run as root")
        return 1
    motor = Drv2624()
    dev = FfDevice()
    deadline = None
    running = None
    try:
        while True:
            timeout = None if deadline is None else max(0.0, deadline - time.monotonic())
            ready, _, _ = select.select([dev.fd], [], [], timeout)
            if not ready:
                if running is not None:
                    motor.stop()
                    log("watchdog stopped effect %d" % running)
                running, deadline = None, None
                continue
            for _, _, etype, code, value in dev.read_events():
                if etype == EV_UINPUT and code == UI_FF_UPLOAD:
                    dev.handle_upload(value)
                elif etype == EV_UINPUT and code == UI_FF_ERASE:
                    dev.handle_erase(value)
                elif etype == EV_FF and code == FF_GAIN:
                    dev.gain = max(0, min(0xFFFF, value))
                elif etype == EV_FF and code in dev.effects:
                    strong, weak, length = dev.effects[code]
                    if value > 0:
                        amp = amplitude(strong, weak, dev.gain)
                        motor.start(amp)
                        run_ms = length if 0 < length < MAX_RUN_MS else MAX_RUN_MS
                        running, deadline = code, time.monotonic() + run_ms / 1000.0
                        log("play effect %d amp %d" % (code, amp))
                    else:
                        motor.stop()
                        running, deadline = None, None
                        log("stop effect %d" % code)
    finally:
        dev.close()
        motor.close()


if __name__ == "__main__":
    sys.exit(main())
