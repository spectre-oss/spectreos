"""Check both passive snapshots in a verified full-speed Lab export."""
from pathlib import Path
import re
import sys
from verify_export import audit

GROUPS = set("""class/input bus/iio/devices class/sound class/ieee80211 class/bluetooth
class/remoteproc class/wwan class/gnss class/nfc class/video4linux class/media
bus/slimbus/devices bus/qrtr/devices""".split())


def samples(log):
    result = []
    times = []
    for sample in (1, 2):
        groups = re.findall(rf";bindings {sample} (\S+) present=(yes|no) count=(\d+)$", log, re.M)
        if len(groups) != len(GROUPS) or {g[0] for g in groups} != GROUPS:
            raise ValueError("incomplete or duplicate subsystem")
        names = re.findall(rf";binding {sample} (\S+) (\S+) name=(.+)$", log, re.M)
        for group, present, count in groups:
            if present == "no" and int(count):
                raise ValueError("devices in absent group")
            if group in ("class/input", "bus/iio/devices"):
                if len({node for g, node, _ in names if g == group}) != int(count):
                    raise ValueError("missing device names")
        stamps = re.findall(rf"^\d+,\d+,(\d+),[^;]*;bindings {sample} complete$", log, re.M)
        if len(stamps) != 1:
            raise ValueError("missing completion marker")
        times.append(int(stamps[0]))
        result.append((sorted(groups), sorted(names)))
    if result[0] != result[1] or times[1] - times[0] < 6_000_000:
        raise ValueError("inconsistent or prematurely repeated inventory")
    return result[0], times


def nfc_registration(log):
    (groups, _), _ = samples(log)
    if ("class/nfc", "yes", "1") not in groups:
        raise ValueError("expected exactly one NFC controller")
    rows = re.findall(r";nfc-bind (.*)$", log, re.M)
    expected = [f"{i} nfc0 compatible=nxp,pn553,nxp,nxp-nci-i2c, driver=yes addr28=yes"
                for i in (1, 2)]
    if rows != expected:
        raise ValueError(f"NFC binding mismatch {rows}")
    print("PASS PN553 DT, nxp-nci_i2c and address 0x28 at both samples")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    audit(folder, False)
    log = sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text()
    if "--nfc" in sys.argv[2:]:
        nfc_registration(log)
    else:
        print(samples(log))
