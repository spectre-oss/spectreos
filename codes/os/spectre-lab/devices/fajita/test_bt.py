"""Reject misleading versions, missing registration and failed regdb reloads."""
from verify_bt import identify
from pathlib import Path
import sys

log = sorted(Path(sys.argv[1]).glob('snapshot-*.kmsg'))[-1].read_text()
identify(log)
for a, b in [('reload=0', 'reload=-61'), ('bound=1', 'bound=0'),
             ('0x00000201', '0x00000202'), ('0x02140201', '0x02140202'),
             ('crbtfw21.tlv', 'crbtfw22.tlv'), ('class/bluetooth present=yes count=1',
                                                'class/bluetooth present=yes count=0')]:
    try:
        identify(log.replace(a, b))
    except ValueError:
        continue
    raise ValueError(a)
print('PASS six negative controls')
