# SPDX-License-Identifier: GPL-2.0-only
"""Compare the virtual module build with the already guarded phone baseline."""
from pathlib import Path
import sys


def config(path):
    return dict(row[7:].split('=', 1) for row in path.read_text().splitlines()
                if row.startswith('CONFIG_'))


def check(base, actual):
    expected = base.copy()
    for key in ('BT_QCA', 'BT_HCIUART', 'NFC_NXP_NCI', 'NFC_NXP_NCI_I2C',
                'ATH10K_SNOC', 'SND_ALOOP'):
        if expected.get(key) != 'y':
            raise ValueError(f'not a built-in baseline driver: {key}')
        expected[key] = 'm'
    for key in ('STRICT_MODULE_RWX', 'MODULE_SIG_FORMAT', 'MODULES', 'MODULE_SIG',
                'MODULE_SIG_FORCE', 'MODULE_SIG_ALL', 'MODULE_SIG_SHA256',
                'MODULES_TREE_LOOKUP', 'MODULE_SIG_KEY_TYPE_RSA'):
        expected[key] = 'y'
    expected.update(LOCALVERSION='"-fajita-virt"', MODULE_SIG_HASH='"sha256"',
                    MODPROBE_PATH='"/sbin/modprobe"', MODULE_SIG_KEY='"certs/signing_key.pem"')
    delta = sorted(k for k in expected.keys() | actual.keys() if expected.get(k) != actual.get(k))
    if delta:
        raise ValueError(f'unexpected virtual kernel differences {delta}')


if __name__ == '__main__':
    root = Path(sys.argv[1])
    base = config(root / 'combined/.config')
    current = config(root / 'module-virt/.config')
    check(base, current)
    for key, value in [('MODULE_SIG_FORCE', 'n'), ('SCSI', 'm'), ('MMC', 'y'),
                       ('SND_ALOOP', 'y'), ('LOCALVERSION', '"-fajita-lab"'),
                       ('MODULE_FORCE_LOAD', 'y')]:
        try:
            check(base, dict(current, **{key: value}))
        except ValueError:
            continue
        raise ValueError(f'accepted {key}={value}')
    print('PASS exact virtual profile and six policy controls')
