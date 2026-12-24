# SPDX-License-Identifier: GPL-3.0-only
"""Run the independent, diskless ARM64 guest tests concurrently."""
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
import subprocess
import sys
import time

groups = {
    'empty': ['module-virt.sh', '--control'],
    'builtin': ['module-virt.sh', '--builtin'],
    'signed': ['module-virt.sh'],
    'slider': ['slider-virt.sh'],
    'usb-pair': ['wake-virt.sh'],
    'screen': ['screen-virt.sh'],
}


def run(args):
    start = time.monotonic()
    p = subprocess.run(['bash', *args], cwd=Path(__file__).parent,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    return p.returncode, time.monotonic()-start, p.stdout


if __name__ == '__main__':
    start = time.monotonic()
    failed = []
    with ThreadPoolExecutor(max_workers=len(groups)) as pool:
        jobs = {pool.submit(run, args): name for name, args in groups.items()}
        for job in as_completed(jobs):
            name = jobs[job]
            code, duration, output = job.result()
            print('FAIL' if code else 'PASS', name, f'{duration:.2f}s', flush=True)
            if code:
                failed.append(name)
                print(output, file=sys.stderr)
    print(f'Elapsed {time.monotonic()-start:.2f}s')
    sys.exit(bool(failed))
