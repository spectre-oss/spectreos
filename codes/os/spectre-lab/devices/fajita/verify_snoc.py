"""Verify the modem-disabled SNOC boundary separately from board matching."""
from pathlib import Path
import re
import sys
from verify_bt import capture
from verify_rom import check

image = 'd085cda81660bdd8ee52c805f303101a54b2a9a32489866e61218c9b71289efc'


def verify(log):
    if re.findall(r';lab-wlfw (.*)$', log, re.M) != ['sample=1 v1=0', 'sample=2 v1=0']:
        raise ValueError('WLFW enumeration incomplete or service state changed')
    if 'platform 18800000.wifi: Adding to iommu group' not in log:
        raise ValueError('missing SNOC platform node')
    if re.search(r'qmi chip_id|board-2\.bin|failed to register wlfw', log, re.I):
        raise ValueError('check service or board state')
    check(log, snoc=1)


if __name__ == '__main__':
    log = capture(Path(sys.argv[1]), image)
    verify(log)
    for old, new in [('v1=0', 'v1=-11'), ('v1=0', 'v1=1'), ('sample=2', 'sample=3'),
                     ('ath10k_snoc registered=1 bound=1', 'ath10k_snoc registered=1 bound=0'),
                     ('18800000.wifi', 'other.wifi')]:
        try:
            verify(log.replace(old, new))
        except ValueError:
            continue
        raise ValueError(old)
    print('PASS SNOC bound twice, no WLFW v1 advertised, five negative controls')
