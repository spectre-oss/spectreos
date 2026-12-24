"""Verify CPU policies from a recovered platform trial."""
from pathlib import Path
import re
import sys

from verify_uboot import check


def policies(log):
    if "CPUFreq HW driver failed" in log or "already exists in 'opp'" in log:
        raise ValueError("CPUFreq initialization failure")
    for cpu in (0, 4):
        mask = " ".join(map(str, range(cpu, cpu + 4)))
        pattern = (rf";platform ([123]) policy{cpu} driver=qcom-cpufreq-hw cpus={mask} "
                   r"khz=(\d+) min=(\d+) max=(\d+)$")
        rows = re.findall(pattern, log, re.M)
        if [r[0] for r in rows] != list("123"):
            raise ValueError(f"missing or duplicate samples for policy{cpu}")
        for _, freq, low, high in rows:
            if not 0 < int(low) <= int(freq) <= int(high):
                raise ValueError(f"policy{cpu} outside limits")
        print(f"policy{cpu} kHz", *(r[1] for r in rows))


def scaling(log):
    for cpu in (0, 4):
        rows = re.findall(rf";scale policy{cpu} (\w+) khz=(\d+) min=(\d+) max=(\d+) "
                          r"transitions=(\d+) governor=schedutil$", log, re.M)
        if [r[0] for r in rows] != ["before", "limited", "restored"]:
            raise ValueError("incomplete scaling sequence")
        a, b, c = [list(map(int, row[1:])) for row in rows]
        if not (a[1:3] == c[1:3] and a[1] == b[0] == b[1] == b[2]
                and b[0] < a[0] <= a[2] and b[0] < c[0] <= c[2]
                and a[3] < b[3] < c[3]):
            raise ValueError("transition or restoration failed")
        if not re.search(rf";cooling cpufreq-cpu{cpu} state=\d+ max=[1-9]\d*$", log, re.M):
            raise ValueError("missing cooling device")
    for cpu in range(8):
        if f";zone cpu{cpu}-thermal governor=step_wise mode=enabled" not in log:
            raise ValueError("inactive thermal zone")
    print("PASS both policy transitions, restoration and eight CPU thermal zones")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    check(folder)
    log = sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text()
    policies(log)
    if "--scaling" in sys.argv[2:]:
        scaling(log)
