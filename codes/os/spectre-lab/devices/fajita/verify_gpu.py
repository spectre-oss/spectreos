# SPDX-License-Identifier: GPL-3.0-only
"""Verify the firmware-free negative control. Success means 3D was unavailable."""
import errno
from pathlib import Path
import sys
import verify_display
from verify_link import require, verify


def check(data):
    failure = b"Direct firmware load for qcom/a630_sqe.fw failed with error -2"
    require(failure in data, "missing SQE failure")
    lines = [line.split(b";", 1)[1] for line in data.splitlines() if b";gpu-lab " in line]
    expected = [f"gpu-lab node={node} driver=msm gpu-errno={errno.ENXIO} "
                f"chip-errno={errno.ENXIO} gpu=0 chip=0" for node in ("card0", "renderD128")]
    require(lines == [s.encode() for s in expected], "unexpected MSM result")
    require(data.index(failure) < data.index(lines[0]), "late firmware failure")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    verify(folder, False)
    verify_display.verify(folder)
    check(max(folder.glob("snapshot-*.kmsg")).read_bytes())
    print("Confirmed SQE missing and MSM 3D unavailable on both DRM nodes")
