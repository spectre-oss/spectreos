"""Reject degraded or incomplete Lab registration evidence."""
from pathlib import Path
import sys
from verify_wireless import verify

log = sorted(Path(sys.argv[1]).glob('snapshot-*.kmsg'))[-1].read_text()
verify(log)
for old, new in [('registered=1', 'registered=0'), ('bound=0', 'bound=1'),
                 ('wireless 2', 'lost 2'), ('HCI UART protocol QCA registered', 'missing'),
                 ('class/bluetooth present=yes count=0', 'class/bluetooth present=yes count=1'),
                 ('class/ieee80211 present=yes count=0', 'class/ieee80211 present=no count=0')]:
    try:
        verify(log.replace(old, new))
    except ValueError:
        continue
    raise ValueError(old)
print('PASS six negative controls')
