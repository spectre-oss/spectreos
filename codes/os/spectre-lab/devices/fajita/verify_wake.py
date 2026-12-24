# SPDX-License-Identifier: GPL-2.0-only
"""Separate transport continuity from wakeup error accounting."""
from pathlib import Path
import sys
import re


def audit(folder):
    files = sorted(folder.glob('snapshot-*.kmsg'))
    data = files[-1].read_bytes()
    errors = re.findall(rb'^\d+,\d+,(\d+),[^;]*;dwc3 [^\n]*: (?:remote wakeup not configured|not armed for remote wakeup)$', data, re.M)
    return len(errors), (int(errors[-1])-int(errors[0])) if errors else 0


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    if folder.name == 'private':
        runs = [p for p in folder.iterdir() if any(p.glob('snapshot-*.kmsg'))]
        affected = {p.name: audit(p) for p in runs}
        print('Captures', len(runs), 'errors', sum(n for n, span in affected.values()))
        for name,(n,span) in sorted(affected.items()):
            if n:
                print(name, n, 'errors spanning', span, 'us')
    else:
        if audit(folder)[0]:
            raise ValueError('DWC3 remote wake error in capture')
        data = max(folder.glob("snapshot-*.kmsg")).read_bytes()
        if b";fajita-lab ACM unarmed wake deferred\n" in data:
            print("ACM deferred an unarmed wake. No DWC3 wake errors observed.")
        else:
            print("No DWC3 wake errors. Unarmed branch unverified.")
