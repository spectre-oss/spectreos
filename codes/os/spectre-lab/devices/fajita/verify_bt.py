"""Compare verified Lab captures before and after the WCN power driver."""
from pathlib import Path
import re
import sys
from verify_peripherals import audit, samples

baseline = '2dfe2ff1604a7aac44ddc4b7538c88acf12e88a2129d1bc7ba59905dbcc898bd'
powered = '84e62eadd991b9e381689c4cdde9013a802dd60ba49c1c1f250dea9242ea764c'


def capture(folder, digest):
    if (folder / 'digest').read_text().strip() != digest:
        raise ValueError('image mismatch')
    audit(folder, False)
    return sorted(folder.glob('snapshot-*.kmsg'))[-1].read_text()


def registration(log, bound, snoc=0):
    samples(log)
    ids = re.findall(r';lab-regdb family=(\d+) reload=0$', log, re.M)
    if len(ids) != 1 or int(ids[0]) <= 16 or 'regulatory.db' in log:
        raise ValueError('regulatory database')
    for i in [1, 2]:
        for row in [f'wireless {i} serial/hci_uart_qca registered=1 bound={bound}',
                    f'wireless {i} platform/ath10k_snoc registered=1 bound={snoc}',
                    f'bindings {i} class/ieee80211 present=yes count=0']:
            if log.count(';' + row + '\n') != 1:
                raise ValueError(row)
    if ('wait for supplier /wcn3990-pmu/regulators/ldo3' in log) != (bound == 0):
        raise ValueError('WCN regulator status')
    print('PASS kernel regulatory database reload and driver state', bound)


def identify(log, snoc=0):
    registration(log, 1, snoc)
    for i in [1, 2]:
        if log.count(f';bindings {i} class/bluetooth present=yes count=1\n') != 1:
            raise ValueError('HCI count')
    fields = ['Product ID', 'SOC Version', 'ROM Version', 'Patch Version']
    values = []
    for field in fields:
        value, = re.findall(rf';Bluetooth: hci0: QCA {field} *:0x([0-9a-f]{{8}})$', log, re.M)
        values.append(int(value, 16))
    product, soc, rom, patch = values
    controller = ((soc << 16) | rom) & 0xffffffff
    suffix = ((rom & 0xf00) >> 4) | (rom & 15)
    if values != [10, 0x40010214, 0x201, 1]:
        raise ValueError(values)
    for expected in [f'QCA controller version 0x{controller:08x}',
                     f'Direct firmware load for qca/crbtfw{suffix:02x}.tlv failed with error -2']:
        if expected not in log:
            raise ValueError(expected)
    print(f'PASS controller {controller:#010x}, ROM {rom:#06x}, missing patch suffix {suffix:02x}')
    for line in log.splitlines():
        if 'wcn3990-pmu: error' in line or 'preshutdown_cmd failed' in line:
            print('OPEN', line.split(';', 1)[-1])


if __name__ == '__main__':
    registration(capture(Path(sys.argv[1]), baseline), 0)
    identify(capture(Path(sys.argv[2]), powered))
