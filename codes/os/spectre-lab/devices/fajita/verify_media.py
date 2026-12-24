"""Audit registration separately from camera power-domain health."""
import re
import sys
from pathlib import Path
from verify_peripherals import audit, samples


def registered(log):
    (groups, names), _ = samples(log)
    if ("class/video4linux", "yes", "0") not in groups or any(
            "spmi_haptics" in name for _, _, name in names):
        raise ValueError("unexpected active endpoint or missing V4L2 class")
    adapters = None
    for i in (1, 2):
        drivers = re.findall(rf";registered {i} (.+)$", log, re.M)
        if sorted(drivers) != ["imx371", "imx376", "imx519", "lc898217xc", "spmi-haptics"]:
            raise ValueError("missing or duplicate driver")
        for device in ("sdm845-camcc ad00000.clock-controller", "i2c-qcom-cci ac4a000.cci"):
            if f";bound {i} {device}\n" not in log:
                raise ValueError(f"unbound {device}")
        current = set(re.findall(rf";cci {i} (i2c-\d+)$", log, re.M))
        if len(current) != 2 or (adapters is not None and adapters != current):
            raise ValueError("inconsistent CCI adapters")
        adapters = current
    return sorted(adapters)


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    audit(folder, False)
    log = sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text()
    print("Registered drivers and CCI adapters", registered(log))
    if "titan_top_gdsc status stuck" in log or "WARNING: drivers/clk/qcom/gdsc.c" in log:
        raise SystemExit("FAIL power-domain health despite registration")
