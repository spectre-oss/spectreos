"""Check the two-sensor registration trial independently of capture."""
from pathlib import Path
import re
import sys
from verify_titan import audit, trace
from verify_peripherals import samples


def graph(log):
    (groups, _), _ = samples(log)
    _, faults = trace(log, True)
    if faults or ("class/video4linux", "yes", "33") not in groups:
        raise ValueError("power faults or incomplete registration")
    if re.search(r"camss: .*dummy regulator|output lines suppressed|WARNING:|BUG:", log):
        raise ValueError("receiver supply, logging or kernel warning")
    for i in (1, 2):
        def rows(label):
            return sorted(re.findall(rf";{label} {i} (.+)$", log, re.M))
        if rows("graph-result") != ["0"] or rows("graph") != ["entities=33 pads=61 links=95"]:
            raise ValueError("incomplete topology")
        if rows("route") != ["imx371 16-0010 -> msm_csiphy2 flags=3",
                             "imx376 17-0010 -> msm_csiphy1 flags=3"]:
            raise ValueError(f"unexpected sensor links {rows('route')}")
        if rows("graph-power") != ["16-0010 suspended", "17-0010 suspended",
                                   "acb3000.camss suspended"]:
            raise ValueError("runtime suspension not confirmed")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    audit(folder, False)
    log = sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text()
    graph(log)
    print("PASS both CAMSS graphs, sensor links and suspended devices")
