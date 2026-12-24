"""Audit the isolated Fajita board and QRTR observations."""
from pathlib import Path
import re
import sys
from verify_snoc import verify, capture

image = '8d1e35c6e49be999a3d01b3dd4400049a5e8cd574d7c95aaf8c02dfa7454b18a'


def check(log):
    # /dev/kmsg escapes the embedded newline in a single userspace write.
    # Split only adjacent reports carrying the same sample number.
    log = re.sub(r'(;lab-wlfw sample=([12]) v1=0)\\x0a(?=lab-services sample=\2 )',
                 r'\1\n;', log)
    verify(log)
    rows = re.findall(r';lab-services (.*)$', log, re.M)
    if rows != [f'sample={i} pds=0 loc=0 uim=0 dms=0 nas=0 wds=0' for i in [1, 2]]:
        raise ValueError('incomplete listing or unexpected services with MSS disabled')
    for i in [1, 2]:
        if log.count(f';bindings {i} class/remoteproc present=yes count=0\n') != 1:
            raise ValueError('unexpected remoteproc state')
    board, = re.findall(r';lab-board (.*)$', log, re.M)
    if not re.fullmatch(r'size=(68|72|128) hw=\d+ rf1=\d+ rf2=\d+ rf3=\d+ aboard=\d+', board):
        raise ValueError(f'no board evidence ({board})')
    return board


if __name__ == '__main__':
    print(check(capture(Path(sys.argv[1]), image)))
