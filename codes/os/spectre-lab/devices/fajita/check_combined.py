"""Require the exact union of validated Lab profiles before packaging."""
from pathlib import Path
import sys
import hashlib


def options(path):
    return {s for s in path.read_text().splitlines() if s.startswith('CONFIG_')}


def check(w):
    expected = set()
    for profile in ('wcn-kernel', 'audio-kernel', 'nfc-kernel'):
        folder = w / profile
        cfg = folder / '.config'
        if hashlib.sha256(cfg.read_bytes()).hexdigest() + '  .config' not in (folder / 'SHA256SUMS').read_text().splitlines():
            raise ValueError(profile)
        expected.update(options(cfg))
    k = w / 'combined'
    delta = options(k / '.config') ^ expected
    if delta:
        raise ValueError(delta)
    image = (k / 'arch/arm64/boot/Image').read_bytes()
    for marker in (b'WCN3990 ROM shutdown returned from power-off', b'lab-board size=',
                   b'ngd-lab QMI lookup registration'):
        if marker not in image:
            raise ValueError(marker)
    symbols = {row.split()[-1] for row in (k / 'System.map').read_text().splitlines() if row}
    for name in ('nxp_nci_i2c_probe', 'qcom_slim_ngd_init', 'ath10k_snoc_probe',
                 'qca_hci_shutdown', 'loopback_probe', 'fajita_board_sample'):
        if name not in symbols:
            raise ValueError(name)
    print('PASS exact WCN, audio and NFC config union and six linked entry points')


if __name__ == '__main__':
    check(Path(sys.argv[1]))
