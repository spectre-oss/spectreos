"""One real boot must supply every observation. Never merge capture directories."""
from pathlib import Path
import sys
from verify_bt import capture
from verify_peripherals import nfc_registration
from verify_services import check as services
from verify_ngd import compare

image = 'e5a29efc0cf80b4b31e28c07909391a6d48f00352761fc4117749932b5a7c67a'


def check(before, log):
    nfc_registration(log)
    compare(before, log)
    return services(log)


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    log = capture(folder, image)
    baseline = folder.parent / 'uboot.kfkQBeet'
    before = capture(baseline, '8b7366b472d8583237379b5febe9f7bfa05e0cf152b1e21a7fea0676565aff8e')
    print(check(before, log))
