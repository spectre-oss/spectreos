"""Synthetic verifier checks only. No live board values are inferred."""
from pathlib import Path
import sys
from verify_services import check as verify_log
from contextlib import redirect_stdout
from io import StringIO

def check(log):
    with redirect_stdout(StringIO()):
        return verify_log(log)

log = sorted(Path(sys.argv[1]).glob('snapshot-*.kmsg'))[-1].read_text()
try:
    check(log)
except ValueError:
    pass
else:
    raise ValueError('accepted old log')
log += '6,600,14000000,-;lab-board size=68 hw=31 rf1=1 rf2=2 rf3=3 aboard=2\n'
for i in [1, 2]:
    log += f'6,60{i},15000000,-;lab-services sample={i} pds=0 loc=0 uim=0 dms=0 nas=0 wds=0\n'
check(log)
for old, new in [('loc=0','loc=1'), ('uim=0','uim=1'), ('pds=0','pds=-1'),
                 ('size=68','size=4'), ('lab-services sample=2','missing'),
                 ('class/remoteproc present=yes count=0','class/remoteproc present=yes count=1')]:
    try:
        check(log.replace(old, new))
    except ValueError:
        continue
    raise ValueError(old)
print('PASS synthetic log, legacy rejection and six negative controls')
