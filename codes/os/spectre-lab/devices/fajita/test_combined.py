"""In-memory parser fixtures only. No test creates or saves a device capture."""
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
import re
import sys
from verify_combined import check


def sample(name):
    folder = Path(sys.argv[1]) / ('uboot.' + name)
    return sorted(folder.glob('snapshot-*.kmsg'))[-1].read_text()


before = sample('kfkQBeet')
audio = sample('Vl987m2K')
nfc = sample('yN7gZuzv')
snoc = sample('GDAGnx3W')
fixture = re.sub(r'^.*slim-ngd.*Failed to create device link.*\n', '', snoc, flags=re.M)
fixture = fixture.replace('class/nfc present=no count=0', 'class/nfc present=yes count=1')
fixture = fixture.replace('class/sound present=no count=0', 'class/sound present=yes count=7')
for row in audio.splitlines():
    if re.search(r';audio-|;pcm-|ngd-lab|;ngd-state|MultiMedia1: error', row):
        fixture += row + '\n'
for row in nfc.splitlines():
    if ';nfc-bind' in row:
        fixture += row + '\n'
fixture += '6,600,14000000,-;lab-board size=68 hw=31 rf1=1 rf2=2 rf3=3 aboard=2\n'
for i in [1, 2]:
    fixture += f'6,60{i},15000000,-;lab-services sample={i} pds=0 loc=0 uim=0 dms=0 nas=0 wds=0\n'
with redirect_stdout(StringIO()):
    check(before, fixture)
    bad = [audio, nfc, snoc]
    for marker in ('ngd-state 1', 'pcm-result 0', 'nfc-bind 2', 'lab-board size=',
                   'lab-services sample=1', 'WCN3990 ROM shutdown', 'lab-regdb family=',
                   'lab-wlfw sample=2'):
        bad.append(fixture.replace(marker, 'invalid', 1))
    for log in bad:
        try:
            check(before, log)
        except ValueError:
            continue
        raise ValueError('incomplete fixture accepted')
print('PASS combined parser fixture, three isolated profiles rejected and eight missing signals rejected')

# Reproduce the two lines emitted in a single /dev/kmsg write on Fajita.
packed = fixture
for i in [1, 2]:
    row, = re.findall(rf'^.*;lab-services sample={i} .*$', packed, re.M)
    key = f';lab-wlfw sample={i} v1=0'
    packed = packed.replace(row + '\n', '').replace(key, key + r'\x0a' + row.split(';')[1])
with redirect_stdout(StringIO()):
    check(before, packed)
    for old, new in [(r'\x0a', r'\x0b'), ('pds=0', 'pds=1'), ('v1=0', 'v1=1'),
                     ('lab-services sample=1', 'lab-services sample=2')]:
        try:
            check(before, packed.replace(old, new, 1))
        except ValueError:
            continue
        raise ValueError(f'accepted corrupted packed row {old}')
print('PASS packed reports and four malformed or changed service cases')
