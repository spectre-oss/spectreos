# SPDX-License-Identifier: GPL-3.0-only
"""Control only the dedicated screen session on the saved Fastboot USB port."""
import argparse
import os
import re
import tempfile
from pathlib import Path
import select
import time
import tty

root = Path(__file__).resolve().parents[5] / 'dist/os/spectre-lab/fajita/private'


def command(fd, action):
    tty.setraw(fd)
    packet = action.encode('ascii') + b'\n'
    if os.write(fd, packet) != len(packet):
        raise OSError('short command')
    end = time.monotonic() + 2
    answer = b''
    while len(answer) < 144 and time.monotonic() < end:
        if select.select([fd], [], [], max(0, end-time.monotonic()))[0]:
            data = os.read(fd, 64)
            if not data:
                raise OSError('USB disconnected')
            answer += data
            if b'\n' in answer:
                break
    if action == 'SWITCH':
        match = re.fullmatch(rb'FAJITA-SCREEN SWITCH ([0-7] [0-2] [01](?: [0-9]{1,20}){4})\n', answer)
        if not match:
            raise OSError('switch snapshot unavailable or malformed')
        values = tuple(map(int, match[1].split()))
        if max(values) >= 1 << 64:
            raise OSError('counter overflow')
        return values
    allowed = ['OFF', 'ON', 'B'] if action == 'STATUS' else [action]
    for state in allowed:
        if answer == f'FAJITA-SCREEN {state}\n'.encode():
            return state
    raise OSError('missing or unexpected display acknowledgement')


def record(fd, duration):
    if command(fd, 'STATUS') != 'OFF':
        raise OSError('screen must be off')
    previous = None
    with tempfile.NamedTemporaryFile('w', dir=root, prefix='switch.', delete=False) as log:
        print(log.name, flush=True)
        started = time.monotonic()
        while time.monotonic()-started < duration:
            row = command(fd, 'SWITCH')
            elapsed = time.monotonic()-started
            if previous and any(a < b for a,b in zip(row[3:], previous[3:])):
                raise OSError('interrupt counter reset')
            print(f'{elapsed:.3f}', *row, file=log, flush=True)
            if row != previous:
                mask, profile, lid, *irq = row
                print(f'{elapsed:.2f}s contacts={mask} profile={profile} lid={lid} IRQ={irq}', flush=True)
            previous = row
            time.sleep(.10)
        if command(fd, 'STATUS') != 'OFF':
            raise OSError('screen no longer off')
        print('END OFF', file=log)
    return 'Screen remained off at every switch sample'


def run(action, wait, duration=0):
    name = (root / 'screen-port').read_text().strip()
    port = Path('/sys/bus/usb/devices') / name
    end = time.monotonic() + wait
    while True:
        try:
            if [(port / key).read_text().strip() for key in ('idVendor','idProduct','serial')] != [
                    '1d6b','0104','FAJITA-SCREEN-01']:
                raise OSError('expected the dedicated Fajita screen session')
            devices = [p for p in Path('/sys/class/tty').glob('ttyACM*')
                       if port.resolve() in p.resolve().parents]
            if len(devices) != 1:
                raise OSError('waiting for the matching USB ACM port')
            fd = os.open('/dev/' + devices[0].name, os.O_RDWR | os.O_NONBLOCK | os.O_NOCTTY)
            try:
                if duration:
                    return record(fd, duration)
                return command(fd, action)
            finally:
                os.close(fd)
        except OSError:
            if time.monotonic() >= end or action in ('FASTBOOT', 'SWITCH'):
                raise
            time.sleep(.2)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', type=str.upper, choices=['STATUS','OFF','ON','B','FASTBOOT','SWITCH'])
    parser.add_argument('--wait', type=int, default=2)
    parser.add_argument('--seconds', type=int, default=0)
    args = parser.parse_args()
    if args.seconds and (args.action != 'SWITCH' or not 1 <= args.seconds <= 120):
        parser.error('--seconds requires SWITCH and a duration from 1 to 120')
    print(run(args.action, args.wait, args.seconds))
