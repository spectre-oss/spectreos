#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Supervised Fajita test cycle with screen-off parking and verified recovery."""
import argparse
import fcntl
import os
from pathlib import Path
import re
import subprocess
import sys
import time

here = Path(__file__).resolve().parent
lab = here.parents[4] / 'dist/os/spectre-lab/fajita'
private = lab / 'private'
profiles = ('contacts', 'slider', 'wake', 'input', 'combined')


def control(action):
    return subprocess.check_output(
        [sys.executable, '-B', 'screen-control.py', action], cwd=here,
        timeout=7, text=True).strip()


def fastboot():
    rows = subprocess.check_output(['fastboot', 'devices'], text=True, timeout=5).splitlines()
    if not rows:
        return False
    serial = (private / 'serial').read_text().strip()
    if not serial or [row.split() for row in rows] != [[serial, 'fastboot']]:
        raise RuntimeError('Unexpected Fastboot device list')
    return True


def leave_session():
    if fastboot():
        return
    if control('STATUS') not in ('OFF', 'ON', 'B') or control('FASTBOOT') != 'FASTBOOT':
        raise RuntimeError('Missing Lab exit acknowledgement')
    deadline = time.monotonic() + 30
    while not fastboot():
        if time.monotonic() >= deadline:
            raise RuntimeError('Fastboot return timed out')
        time.sleep(.25)


def park():
    if fastboot():
        subprocess.run(['bash', 'input-trial.sh', '--screen'], cwd=here, check=True)
    elif control('OFF') != 'OFF':
        raise RuntimeError('Missing screen off acknowledgement')
    if control('STATUS') != 'OFF':
        raise RuntimeError('Screen did not read back as off')
    print('Lab display OFF confirmed', flush=True)


def trial(profile):
    if profile == 'combined':
        from verify_combined import image
        args = ['uboot-trial.sh', 'build.SMSxtjIW', image]
        prefix = 'uboot'
    else:
        args = ['input-trial.sh'] + ([] if profile == 'input' else ['--' + profile])
        prefix = 'input'
    folder = None
    with subprocess.Popen(['bash', *args], cwd=here, stdout=subprocess.PIPE,
                          text=True) as child:
        for line in child.stdout:
            print(line, end='', flush=True)
            path = Path(line.strip())
            if path.parent == private and re.fullmatch(prefix+r'\.[A-Za-z0-9]{8}', path.name):
                folder = path
        rc = child.wait()
    # Only the existing guarded launcher writes this after rechecking the
    # device identity, product, unlocked state, slot and boot flags.
    if folder is None or not (folder / 'recovery').is_file() or not fastboot():
        raise RuntimeError('Recovery unverified. No further boot attempted.')
    if not rc and profile == 'combined':
        rc = subprocess.run([sys.executable, '-B', 'verify_combined.py', folder], cwd=here).returncode
    return rc


def run(action):
    if action == 'park':
        park()
        return 0
    if action not in profiles:
        raise ValueError(action)
    # Verify both packages before interrupting an existing screen session.
    for name in ('screen', action):
        if name == 'combined':
            subprocess.run(['bash','combined-preflight.sh','build.SMSxtjIW'], cwd=here, check=True)
        else:
            subprocess.run(['sha256sum','--quiet','-c','SHA256SUMS'], check=True,
                           cwd=lab / ('input-fs' if name == 'input' else name))
    leave_session()
    rc = trial(action)
    if rc:
        print(f'{action} verification failed ({rc}). Recovery confirmed.', file=sys.stderr)
    park()
    return rc


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=('park', *profiles))
    args = parser.parse_args()
    os.umask(0o077)
    try:
        with (private / 'lab-session.lock').open('a') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            sys.exit(run(args.action))
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(f'Lab session stopped: {exc}')
