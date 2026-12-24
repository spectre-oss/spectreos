# SPDX-License-Identifier: GPL-3.0-only
"""Report the slider trace only after the normal input and recovery checks."""
from pathlib import Path
import re
import sys
from verify_input_fs import check
from verify_link import require

digest = "14f658c4862b0b07ddf0bc8b5a5642c08cfc36ed2d4f43bd85a7ec5668c5373a"


def trace(log):
    rows = re.findall(r';slider-(.*)$', log, re.M)
    samples = []
    events = []
    pending = None
    for row in rows:
        event = re.fullmatch(r'event (profile=[012]|lid=[01])', row)
        if event:
            events.append((len(samples), event[1]))
            continue
        pins = re.fullmatch(r'contacts second=(\d+) mask=([0-7])', row)
        if pins:
            require(pending is None and int(pins[1]) == len(samples), 'bad contact sequence')
            pending = int(pins[2])
            continue
        irq = re.fullmatch(r'irq second=(\d+) profile=([012]) silent=(\d+) vibrate=(\d+) ring=(\d+) hall=(\d+)', row)
        require(irq and pending is not None, 'missing contacts, IRQs or profile')
        sec, profile, *counts = map(int, irq.groups())
        require(sec == len(samples), 'unpaired IRQ sample')
        if samples:
            require(all(a >= b for a,b in zip(counts, samples[-1][2])), 'IRQ counter reset')
        samples.append((pending, profile, counts))
        pending = None
    require(len(samples) == 28 and pending is None, 'incomplete slider trace')
    return samples, events


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    require((folder/'digest').read_text().strip() == digest and (folder/'recovery').stat().st_size,
            'missing trial digest or recovery')
    check(folder)
    samples, events = trace(max(folder.glob('snapshot-*.kmsg')).read_text())
    for second, row in enumerate(samples):
        if not second or row != samples[second-1]:
            print(second, 'contacts, profile, cumulative IRQs', row)
    print('Events by number of completed samples', events)
