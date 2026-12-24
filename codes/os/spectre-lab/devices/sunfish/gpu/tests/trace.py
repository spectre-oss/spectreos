# SPDX-License-Identifier: GPL-3.0-only
from pathlib import Path
import runpy
import sys
import libfdt

if not __debug__:
    raise RuntimeError("Enable assertions")
summarize = runpy.run_path(str(Path(__file__).resolve().parents[1] / "trace.py"))["summarize"]
tree = libfdt.Fdt(Path(sys.argv[1]).read_bytes())
rows = [
    "3,1,1,-;arm-smmu 15000000.iommu: Unhandled context fault: cbfrsynra=0xc40",
    "3,2,2,-;arm-smmu 15000000.iommu: Unhandled context fault: cbfrsynra=0x800",
    "3,3,3,-;arm-smmu 5040000.iommu: Unhandled context fault: cbfrsynra=0x0",
    "3,4,4,-;arm-smmu 5040000.iommu: Unhandled context fault: cbfrsynra=0x5",
    "3,5,5,-;arm-smmu 5040000.iommu: Unhandled context fault: cbfrsynra=0x800",
    "3,7,7,-;Unhandled context fault: no SID",
    "3,8,8,-;failed to load a630_sqe.fw: preferred=-13 legacy=-2 helper=-110",
    "3,9,9,-;Direct firmware load for qcom/a630_sqe.fw failed with error -2",
]
result = summarize(tree, rows)
assert result["counts"] == dict(display_stream_match=2, gpu_stream_match=1,
                                other_stream=2, unclassified_fault=1,
                                sqe_lookup_exhausted=1, **{"request_a630_sqe.fw": 1})
assert result["first"]["sqe_lookup_exhausted"] == dict(
    sequence=8, timestamp_us=8, preferred=-13, legacy=-2, helper=-110)
assert result["internal_gaps"] == 1
for bad in ([], rows[::-1], rows + rows):
    try:
        summarize(tree, bad)
    except ValueError:
        continue
    raise AssertionError("invalid recording accepted")
print("PASS stream matches, unrelated faults, errors, gap and invalid logs")
