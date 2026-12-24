"""Verify the WCN3990 Lab changes against the original powered run."""
from pathlib import Path
import sys
from verify_bt import capture, identify, powered

image = 'e5c621ce27a0b9909f941a906a2366995f7b5654f9ec85bb59584fd19db2615f'
errors = ('disallowed SPMI write to sid=0, addr=0xC240',
          'wcn3990-pmu: error -EPERM', 'QCA preshutdown_cmd failed (-56)')
marker = ';Bluetooth: hci0: WCN3990 ROM shutdown returned from power-off\n'


def check(log, snoc=0):
    if log.count(marker) != 1 or log.find(marker) < log.find('QCA controller version'):
        raise ValueError('missing or misplaced shutdown marker')
    for problem in ('disallowed SPMI write', 'wcn3990-pmu: error', 'preshutdown_cmd failed',
                    'gpio@c000: write 0x40 failed', 'Kernel panic', 'WARNING: CPU:', 'BUG:'):
        if problem in log:
            raise ValueError(problem)
    identify(log, snoc)


if __name__ == '__main__':
    before = capture(Path(sys.argv[1]), powered)
    identify(before)
    if marker in before or not all(err in before for err in errors):
        raise ValueError('wrong baseline')
    after = capture(Path(sys.argv[2]), image)
    check(after)
    for altered in [after.replace(marker, ''), after + marker, *[after + err for err in errors]]:
        try:
            check(altered)
        except ValueError:
            continue
        raise ValueError('accepted corrupted log')
    print('PASS WCN3990 ROM path, PMIC checks and five negative controls')
