#!/usr/bin/env python3
"""Pixel 4a (sunfish) unified fingerprint service & swipe-to-shade daemon.

Provides:
1. Continuous rear-sensor navigation (module 8 nav-start/nav-poll) that maps
   swipe-down (code 4) and swipe-up (code 3) to Wisp notification shade
   open/close via stmfts touch injection (adapted from context/pixel-4a
   codes/spectre-u/overlay-gui/sunfish-fpc-shade.py using stdlib-only input_event).
2. Peer-authenticated Unix socket (/run/spectre-fingerprint/control.sock)
   compatible with Wisp's SpectreFingerprintBackend (status, list, verify, test),
   cleanly pausing navigation while biometric operations run.
"""
import argparse
import errno
import fcntl
import json
import os
import pwd
import signal
import socket
import socketserver
import struct
import sys
import threading
import time
from pathlib import Path

CONTROL = Path('/sys/bus/platform/devices/sunfish-fpc/control')
LOCK_PATH = Path('/run/lock/sunfish-fpc.lock')
SOCKET_PATH = Path('/run/spectre-fingerprint/control.sock')

WIDTH = 1080
HEIGHT = 2340

# Linux input_event constants (64-bit: struct timeval {long, long}, u16, u16, s32)
INPUT_EVENT_FMT = 'llHHi'
EV_SYN = 0x00
EV_KEY = 0x01
EV_ABS = 0x03
SYN_REPORT = 0
BTN_TOUCH = 0x14a
ABS_X = 0x00
ABS_Y = 0x01
ABS_MT_SLOT = 0x2f
ABS_MT_POSITION_X = 0x35
ABS_MT_POSITION_Y = 0x36
ABS_MT_TRACKING_ID = 0x39

NAV_CODE_UP = 3
NAV_CODE_DOWN = 4


def fpc_status():
    fields = dict(item.split('=', 1) for item in CONTROL.read_text().split())
    return {
        k: ([int(i) for i in v.split(',')] if k == 'ids' else int(v))
        for k, v in fields.items()
    }


def fpc_execute(command):
    """Unbuffered single-write sysfs command; preserves EAGAIN without replay."""
    payload = (command + '\n').encode('ascii')
    with CONTROL.open('wb', buffering=0) as stream:
        written = stream.write(payload)
        if written is None:
            raise BlockingIOError(errno.EAGAIN, 'Fingerprint IRQ not ready')
        if written != len(payload):
            raise OSError(errno.EIO, 'Incomplete fingerprint command')
    return fpc_status()


def find_stmfts_path():
    sys_input = Path('/sys/class/input')
    if not sys_input.exists():
        return None
    for ev in sorted(sys_input.glob('event*')):
        name_file = ev / 'device' / 'name'
        try:
            if name_file.read_text().strip() == 'stmfts':
                dev_path = Path('/dev/input') / ev.name
                if dev_path.exists():
                    return dev_path
        except OSError:
            continue
    return None


def screen_is_off():
    bl_root = Path('/sys/class/backlight')
    if not bl_root.exists():
        return False
    for node in sorted(bl_root.iterdir()):
        try:
            return int((node / 'brightness').read_text().strip()) == 0
        except (OSError, ValueError):
            continue
    return False


def _write_ev(fd, ev_type, code, value):
    now = time.time()
    sec = int(now)
    usec = int((now - sec) * 1_000_000)
    os.write(fd, struct.pack(INPUT_EVENT_FMT, sec, usec, ev_type, code, value))


def inject_touch_swipe(dev_path, y0, y1, x=WIDTH // 2):
    """Inject a smooth vertical touch swipe into stmfts."""
    if dev_path is None:
        return False
    step = 25 if y1 > y0 else -25
    ys = list(range(y0, y1, step))
    if not ys or ys[-1] != y1:
        ys.append(y1)
    tid = int(time.time() * 1000) & 0x7FFF
    fd = os.open(str(dev_path), os.O_WRONLY)
    try:
        _write_ev(fd, EV_ABS, ABS_MT_SLOT, 0)
        _write_ev(fd, EV_ABS, ABS_MT_TRACKING_ID, tid)
        for i, y in enumerate(ys):
            y = max(0, min(HEIGHT - 1, y))
            _write_ev(fd, EV_ABS, ABS_MT_POSITION_X, x)
            _write_ev(fd, EV_ABS, ABS_MT_POSITION_Y, y)
            _write_ev(fd, EV_ABS, ABS_X, x)
            _write_ev(fd, EV_ABS, ABS_Y, y)
            if i == 0:
                _write_ev(fd, EV_KEY, BTN_TOUCH, 1)
            _write_ev(fd, EV_SYN, SYN_REPORT, 0)
            time.sleep(0.004)
        _write_ev(fd, EV_ABS, ABS_MT_TRACKING_ID, -1)
        _write_ev(fd, EV_KEY, BTN_TOUCH, 0)
        _write_ev(fd, EV_SYN, SYN_REPORT, 0)
        return True
    finally:
        os.close(fd)


class SunfishFingerprintDaemon:
    def __init__(self, allowed_uids):
        self.allowed_uids = set(allowed_uids)
        self.lock = threading.Lock()
        self.pause_nav = threading.Event()
        self.stop_event = threading.Event()
        self.touch_path = None
        self.ready = False
        self.enrolled_count = 0
        self.down_count = 0
        self.up_count = 0
        self._nav_active = False

    def ensure_ready_locked(self):
        st = fpc_status()
        if st.get('poisoned'):
            self.ready = False
            return st
        if not st.get('app_id'):
            st = fpc_execute('load')
            if st.get('result'):
                self.ready = False
                return st
        if not st.get('initialized'):
            st = fpc_execute('init')
            if st.get('result'):
                self.ready = False
                return st
        self.ready = True
        return st

    def _stop_nav_locked(self):
        try:
            st = fpc_status()
            if st.get('navigating'):
                fpc_execute('nav-stop')
        except OSError:
            pass
        self._nav_active = False

    def _start_nav_locked(self):
        if self._nav_active or self.stop_event.is_set() or self.pause_nav.is_set():
            return
        st = self.ensure_ready_locked()
        if not self.ready or st.get('poisoned'):
            return
        if not st.get('navigating'):
            st = fpc_execute('nav-start')
        self._nav_active = bool(st.get('navigating'))

    def nav_loop(self):
        last_time = 0.0
        last_code = 0
        while not self.stop_event.is_set():
            if self.pause_nav.is_set():
                time.sleep(0.05)
                continue
            if self.touch_path is None:
                self.touch_path = find_stmfts_path()
            with self.lock:
                if self.pause_nav.is_set() or self.stop_event.is_set():
                    continue
                try:
                    self._start_nav_locked()
                    if not self._nav_active:
                        time.sleep(1.0)
                        continue
                    st = fpc_execute('nav-poll')
                except BlockingIOError:
                    st = None
                except OSError as err:
                    if err.errno == errno.EAGAIN:
                        st = None
                    else:
                        print(f'sunfish-fpc-service: nav-poll error: {err}', flush=True)
                        self._stop_nav_locked()
                        time.sleep(1.0)
                        continue
            if st is None:
                time.sleep(0.007)
                continue

            code = int(st.get('nav_code', 0))
            now = time.monotonic()
            if screen_is_off():
                if not code:
                    last_code = 0
                time.sleep(0.02)
                continue

            if code and (code != last_code or now - last_time > 0.7):
                if code == NAV_CODE_DOWN:
                    if inject_touch_swipe(self.touch_path, 4, min(HEIGHT - 200, 1500)):
                        self.down_count += 1
                        print(f'sunfish-fpc-service: swipe down -> open shade (count={self.down_count})', flush=True)
                elif code == NAV_CODE_UP:
                    if inject_touch_swipe(self.touch_path, min(HEIGHT - 500, 1800), 200):
                        self.up_count += 1
                        print(f'sunfish-fpc-service: swipe up -> close shade (count={self.up_count})', flush=True)
                last_time = now
                last_code = code
            elif not code:
                last_code = 0
            time.sleep(0.007)

        with self.lock:
            self._stop_nav_locked()

    def handle_command(self, action, send_line, arg=''):
        if action == 'status':
            st = fpc_status()
            send_line(dict(
                ok=not bool(st.get('poisoned')),
                ready=self.ready and not bool(st.get('poisoned')),
                enrolled_count=self.enrolled_count,
                navigating=bool(st.get('navigating')),
                swipe_down_count=self.down_count,
                swipe_up_count=self.up_count,
                storage_online=bool(st.get('storage_online')),
                storage_registered=st.get('storage_registered', 0),
                needs_pin=True,
                pin_setup=not Path('/var/lib/mamal-fingerprint/gatekeeper.handle').exists(),
                title='Sensor ready' if self.ready else 'Initializing sensor',
            ))
            return

        if action not in ('list', 'test', 'verify', 'capture', 'enroll', 'delete'):
            send_line(dict(ok=False, title='Unsupported action', message=f'Unknown action: {action}'))
            return

        self.pause_nav.set()
        try:
            with self.lock:
                self._stop_nav_locked()
                st = self.ensure_ready_locked()
                if not self.ready or st.get('poisoned'):
                    send_line(dict(ok=False, ready=False, title='Sensor unavailable',
                                   message='Fingerprint TA is not ready or poisoned.'))
                    return

                if action == 'test':
                    send_line(dict(
                        ok=True,
                        ready=True,
                        app_id=st.get('app_id', 0),
                        enrolled_count=self.enrolled_count,
                        title='Sensor is responding',
                        message='Pixel 4a FPC TA loaded and initialized.',
                    ))
                    return

                if action == 'list':
                    try:
                        st = fpc_execute('fingers')
                        self.enrolled_count = int(st.get('count', 0))
                        send_line(dict(
                            ok=True,
                            enrolled_count=self.enrolled_count,
                            ids=[i for i in st.get('ids', []) if i],
                            title=f'{self.enrolled_count} enrolled fingerprints',
                        ))
                    except OSError as err:
                        send_line(dict(ok=False, enrolled_count=self.enrolled_count,
                                       title='Failed to enumerate fingerprints', message=str(err)))
                    return

                if action == 'capture':
                    send_line(dict(event='progress', title='Touch rear sensor',
                                   message='Place your finger on the rear fingerprint sensor.'))
                    try:
                        st = fpc_execute('capture')
                        send_line(dict(ok=st.get('sensor', -1) == 0, sensor=st.get('sensor', -1),
                                       title='Capture complete'))
                    except OSError as err:
                        send_line(dict(ok=False, title='Capture failed', message=str(err)))
                    return

                if action == 'verify':
                    st = fpc_execute('fingers')
                    self.enrolled_count = int(st.get('count', 0))
                    if self.enrolled_count == 0:
                        send_line(dict(ok=False, matched=False, enrolled_count=0,
                                       title='No enrolled fingerprints',
                                       message='Enroll a fingerprint first.'))
                        return
                    send_line(dict(event='progress', title='Touch rear sensor',
                                   message='Place your finger on the rear sensor.'))
                    # One bounded retry on extraction status -6 (context/pixel-4a fingerprint-enrollment.md).
                    for attempt in range(2):
                        try:
                            st = fpc_execute('match')
                        except OSError as err:
                            if err.errno == errno.ETIMEDOUT:
                                send_line(dict(ok=False, matched=False, title='Timed out'))
                            else:
                                send_line(dict(ok=False, matched=False, title='Verify failed',
                                               message=str(err)))
                            return
                        if st.get('sensor') == -6 and not st.get('poisoned') and attempt == 0:
                            continue
                        matched = st.get('sensor') == 0 and st.get('finger_id', 0) != 0
                        send_line(dict(
                            ok=True,
                            matched=matched,
                            finger_id=st.get('finger_id', 0) if matched else 0,
                            title='Fingerprint matched' if matched else 'Not recognized',
                        ))
                        return

                if action == 'enroll':
                    st = fpc_execute('fingers')
                    self.enrolled_count = int(st.get('count', 0))
                    if self.enrolled_count >= 5:
                        send_line(dict(ok=False, enrolled_count=self.enrolled_count,
                                       title='Maximum fingerprints reached',
                                       message='Up to 5 fingerprints can be enrolled.'))
                        return
                    pin = arg.encode('ascii', 'ignore')
                    if not pin:
                        send_line(dict(
                            ok=False,
                            needs_pin=True,
                            pin_setup=not Path('/var/lib/mamal-fingerprint/gatekeeper.handle').exists(),
                            enrolled_count=self.enrolled_count,
                            title='PIN required',
                            message='Enter a 4–12 digit PIN to authorize fingerprint enrollment.',
                        ))
                        return
                    if not (4 <= len(pin) <= 12 and pin.isdigit()):
                        send_line(dict(
                            ok=False,
                            needs_pin=True,
                            title='Invalid PIN',
                            message='PIN must be 4 to 12 digits.',
                        ))
                        return
                    send_line(dict(event='progress', title='Authorizing with hardware...',
                                   message='Verifying PIN with Keymaster / Gatekeeper.'))
                    try:
                        fpc_execute('auth-init')
                        st = fpc_execute('challenge')
                        import gatekeeper
                        token = gatekeeper.authorize_pin(pin, st['challenge'])
                        fpc_execute('authorize ' + token.hex())
                        fpc_execute('enroll-begin')
                    except Exception as err:
                        code = getattr(err, 'status', getattr(err, 'errno', -1))
                        send_line(dict(
                            ok=False,
                            needs_pin=True,
                            enrolled_count=self.enrolled_count,
                            title='Authorization failed',
                            message=f'PIN authorization rejected (code {code}).',
                        ))
                        return

                    send_line(dict(
                        event='progress',
                        remaining=5,
                        title='Touch rear sensor',
                        message='Place and lift your finger on the rear sensor.',
                    ))
                    for _ in range(25):
                        if self.stop_event.is_set():
                            send_line(dict(ok=False, title='Enrollment cancelled'))
                            return
                        try:
                            st = fpc_execute('enroll-sample')
                        except OSError as err:
                            if err.errno == errno.ETIMEDOUT:
                                send_line(dict(ok=False, enrolled_count=self.enrolled_count,
                                               title='Timed out',
                                               message='No finger touch detected. Try again.'))
                            else:
                                send_line(dict(ok=False, enrolled_count=self.enrolled_count,
                                               title='Capture failed', message=str(err)))
                            return
                        rem = int(st.get('remaining', 0))
                        sensor = int(st.get('sensor', 0))
                        if rem == 0 and sensor == 0:
                            end_st = fpc_execute('enroll-end')
                            fid = int(end_st.get('finger_id', 0))
                            if end_st.get('sensor', -1) == 0 and fid != 0:
                                f_st = fpc_execute('fingers')
                                self.enrolled_count = int(f_st.get('count', 0))
                                send_line(dict(
                                    ok=True,
                                    enrolled_count=self.enrolled_count,
                                    finger_id=fid,
                                    title='Fingerprint added',
                                    message=f'Fingerprint #{self.enrolled_count} enrolled and ready.',
                                ))
                            else:
                                send_line(dict(
                                    ok=False,
                                    enrolled_count=self.enrolled_count,
                                    title='Enrollment incomplete',
                                    message='Fingerprint was not saved by the sensor.',
                                ))
                            return
                        send_line(dict(
                            event='progress',
                            remaining=rem,
                            title='Lift and touch again',
                            message=f'{rem} samples remaining. Move your finger slightly.',
                        ))
                    send_line(dict(ok=False, enrolled_count=self.enrolled_count,
                                   title='Too many attempts',
                                   message='Enrollment did not complete. Please try again.'))
                    return

                if action == 'delete':
                    try:
                        if st.get('app_id'):
                            fpc_execute('unload')
                        self.ready = False
                        st = self.ensure_ready_locked()
                        if self.ready:
                            st = fpc_execute('fingers')
                            self.enrolled_count = int(st.get('count', 0))
                        else:
                            self.enrolled_count = 0
                        send_line(dict(
                            ok=self.ready and self.enrolled_count == 0,
                            ready=self.ready,
                            enrolled_count=self.enrolled_count,
                            title='Fingerprints deleted' if self.enrolled_count == 0 else 'Delete incomplete',
                            message='All enrolled fingerprints have been removed.' if self.enrolled_count == 0 else 'Sensor still reports enrolled templates.',
                        ))
                    except OSError as err:
                        send_line(dict(ok=False, enrolled_count=self.enrolled_count,
                                       title='Delete failed', message=str(err)))
                    return
        finally:
            self.pause_nav.clear()


class FingerprintUnixServer(socketserver.ThreadingUnixStreamServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, server_address, handler_cls, daemon):
        self.fp_daemon = daemon
        super().__init__(server_address, handler_cls)


class FingerprintHandler(socketserver.StreamRequestHandler):
    def handle(self):
        creds = self.connection.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize('3i'))
        _pid, uid, _gid = struct.unpack('3i', creds)
        if uid not in self.server.fp_daemon.allowed_uids:
            self._send(dict(ok=False, title='Permission denied'))
            return
        line = self.rfile.readline(256).decode('utf-8', 'replace').strip()
        if not line:
            return
        parts = line.split(None, 1)
        action = parts[0]
        arg = parts[1].strip() if len(parts) > 1 else ''
        self.server.fp_daemon.handle_command(action, self._send, arg)

    def _send(self, payload):
        self.wfile.write((json.dumps(payload) + '\n').encode('utf-8'))
        self.wfile.flush()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--user', default='spectre')
    args = parser.parse_args()

    if os.geteuid() != 0:
        raise SystemExit('root required')

    allowed_uids = {0}
    try:
        allowed_uids.add(pwd.getpwnam(args.user).pw_uid)
    except KeyError:
        pass

    daemon = SunfishFingerprintDaemon(allowed_uids)

    def _stop(_signum, _frame):
        daemon.stop_event.set()

    signal.signal(signal.SIGTERM, _stop)
    signal.signal(signal.SIGINT, _stop)

    LOCK_PATH.parent.mkdir(parents=True, exist_ok=True)
    SOCKET_PATH.parent.mkdir(parents=True, exist_ok=True)
    if SOCKET_PATH.exists():
        SOCKET_PATH.unlink()

    with open(LOCK_PATH, 'a') as lock_file:
        fcntl.flock(lock_file, fcntl.LOCK_EX)
        with daemon.lock:
            st = daemon.ensure_ready_locked()
            if daemon.ready:
                try:
                    st = fpc_execute('fingers')
                    daemon.enrolled_count = int(st.get('count', 0))
                except OSError:
                    pass
        daemon.touch_path = find_stmfts_path()
        print(f'sunfish-fpc-service: ready={daemon.ready} enrolled={daemon.enrolled_count} touch={daemon.touch_path}', flush=True)

        nav_thread = threading.Thread(target=daemon.nav_loop, name='fpc-nav', daemon=True)
        nav_thread.start()

        server = FingerprintUnixServer(str(SOCKET_PATH), FingerprintHandler, daemon)
        os.chmod(SOCKET_PATH, 0o666)
        server.timeout = 0.5
        try:
            while not daemon.stop_event.is_set():
                server.handle_request()
        finally:
            server.server_close()
            if SOCKET_PATH.exists():
                SOCKET_PATH.unlink()
            nav_thread.join(timeout=3.0)


if __name__ == '__main__':
    main()
