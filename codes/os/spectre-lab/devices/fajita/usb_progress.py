# SPDX-License-Identifier: GPL-3.0-only
"""Read only published capture events. Never open ACM or decide trial success."""
import os
from pathlib import Path
import re
import sys
import time

from frames import coverage
from verify_export import pair
from verify_link import require


class Progress:
    def __init__(self, folder, emit):
        self.folder = folder
        self.emit = emit
        self.count = 0
        self.previous = b''
        self.shown = set()
        self.stopped = False

    def once(self, name):
        if name not in self.shown:
            self.shown.add(name)
            self.emit(name)

    def event(self, row):
        if self.stopped:
            return
        if re.fullmatch(r'[0-9.]+ 1d6b:0104', row):
            self.once('Lab USB connected')
        elif row == 'ACM open':
            self.once('ACM open')
        elif row.startswith('ACM errno'):
            self.emit('ACM read error, waiting for recovery')
        elif row.startswith('snapshot '):
            try:
                self.snapshot(row)
            except (OSError, ValueError):
                self.stopped = True
                self.emit('incomplete or inconsistent export, live checks stopped')

    def snapshot(self, row):
        _, number, start, end, gaps = row.split()
        n = int(number)
        require(n == self.count + 1, 'sequence')
        manifest = self.folder / f'manifest-{n:03}.txt'
        if n == 1 and not manifest.exists():
            self.stopped = True
            self.emit('no paired manifest, using standard final checks')
            return
        data = (self.folder / f'snapshot-{n:03}.kmsg').read_bytes()
        report = manifest.read_bytes()
        pair(report, data)
        require({b'model=OnePlus 6T', b'storage=disabled',
                 b'kernel=7.4.0-rc4-fajita-lab'} <= set(report.splitlines()), 'inventory')
        actual = coverage(data)
        require(actual == (int(start), int(end), int(gaps)) and actual[0] == actual[2] == 0,
                'coverage')
        require(data.startswith(b'KMSG_BEGIN\n') and data.startswith(self.previous) and
                data.endswith(b'KMSG_END\n'), 'continuity')
        self.previous = data.removesuffix(b'KMSG_END\n')
        self.count = n
        self.once('first matched USB payload and kernel log')
        for token, label in ((b';pcm-result 0\n', 'PCM completion marker'),
                             (b';bindings 1 complete\n', 'first inventory marker'),
                             (b';bindings 2 complete\n', 'second inventory marker')):
            if token in data:
                self.once(label)
        if b';lab-board unknown-layout' in data or b';lab-board unavailable' in data:
            self.once('board metadata unavailable')
        if b'WARNING: CPU:' in data or b'BUG:' in data:
            self.once('kernel warning detected')
        if n == 32:
            self.once('32 matched transfers, recovery still pending')


def follow(folder, pid):
    started = time.monotonic()
    def emit(msg):
        print(f'Lab +{time.monotonic()-started:.1f}s  {msg}', flush=True)
    state = Progress(folder, emit)
    cursor = 0
    while time.monotonic() - started < 105:
        try:
            os.kill(pid, 0)
            running = True
        except ProcessLookupError:
            running = False
        try:
            with (folder / 'events').open('rb') as events:
                events.seek(cursor)
                for line in events:
                    if not line.endswith(b'\n'):
                        break
                    cursor += len(line)
                    state.event(line.decode('ascii', 'replace').rstrip('\n'))
        except FileNotFoundError:
            pass
        if not running or state.stopped:
            return
        time.sleep(.15)


if __name__ == '__main__':
    follow(Path(sys.argv[1]), int(sys.argv[2]))
