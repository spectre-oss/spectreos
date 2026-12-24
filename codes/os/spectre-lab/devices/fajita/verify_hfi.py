# SPDX-License-Identifier: GPL-2.0-only
"""Verify a CPU-only trial. No GMU or GPU execution is inferred."""
from pathlib import Path
import sys
from verify_link import require, verify


def check(data):
    lines = [line.partition(b";")[2] for line in data.splitlines() if b";hfi-test " in line]
    require(lines == [b"hfi-test pass cpu-only cold=512 warm=512 commands=5120 bw-rejected=159"],
            "missing, conflicting or incomplete CPU self-test")
    require(b"Direct firmware load for qcom/a630_sqe.fw failed with error -2" in data,
            "unexpected SQE baseline")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    verify(folder, False)
    check(max(folder.glob("snapshot-*.kmsg")).read_bytes())
    print("PASS A630 HFI v1 CPU self-test only")
