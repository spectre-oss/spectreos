"""Require both unbound drivers twice in a recovered Lab export."""
from pathlib import Path
import re
import sys
from verify_peripherals import audit, samples


def verify(log):
    samples(log)
    if log.count(";Bluetooth: HCI UART protocol QCA registered\n") != 1:
        raise ValueError("QCA protocol registration missing")
    rows = re.findall(r';wireless (.*)$', log, re.M)
    expected = [f'{i} {driver} registered=1 bound=0' for i in (1, 2)
                for driver in ('serial/hci_uart_qca', 'platform/ath10k_snoc')]
    if rows != expected:
        raise ValueError(rows)
    for i in (1, 2):
        for group in ('ieee80211', 'bluetooth'):
            if log.count(f';bindings {i} class/{group} present=yes count=0\n') != 1:
                raise ValueError(group)


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    if (folder / "digest").read_text().strip() != "efe43b04364081f7dc1ffd871c45078d4984fdc6da84a23d2809f8a2437f38c3":
        raise ValueError("unexpected test image")
    audit(folder, False)
    verify(sorted(folder.glob('snapshot-*.kmsg'))[-1].read_text())
    print('PASS both drivers registered twice without binding or radio devices')
