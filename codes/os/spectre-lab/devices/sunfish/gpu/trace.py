#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Summarize a Sunfish Lab kmsg capture with its exact board DTB."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import struct
import libfdt


def mapping(tree, device, unit, cells):
    node = tree.path_offset("/soc@0/" + device)
    provider = tree.path_offset("/soc@0/iommu@" + unit)
    if tree.getprop(provider, "#iommu-cells").as_uint32() != cells:
        raise ValueError("unexpected IOMMU cell count")
    raw = tree.getprop(node, "iommus")
    # SM7150 lists a trailing null phandle after the one-cell GPU specifier.
    if unit == "5040000" and len(raw) == 12 and raw[8:] == bytes(4):
        raw = raw[:8]
    spec = struct.unpack(">" + "I" * (cells + 1), raw)
    if spec[0] != tree.get_phandle(provider):
        raise ValueError("unexpected IOMMU provider")
    return spec[1:]


def summarize(tree, lines):
    if b"google,sunfish" not in tree.getprop(0, "compatible").split(b"\0"):
        raise ValueError("expected Sunfish")
    display, mask = mapping(tree, "display-subsystem@ae00000", "15000000", 2)
    gpu, = mapping(tree, "gpu@5000000", "5040000", 1)
    first, counts = {}, Counter()
    previous = None
    gaps = 0
    for line in lines:
        record = re.match(r"^\d+,(\d+),(\d+),[^;]*;(.*)", line)
        if not record:
            continue
        seq, stamp, body = record.groups()
        seq = int(seq)
        if previous is not None:
            if seq <= previous:
                raise ValueError("out of order or mixed captures")
            gaps += seq - previous - 1
        previous = seq
        details = {}
        fault = re.search(r"\b([0-9a-f]+)\.iommu: Unhandled context fault: .*cbfrsynra=(0x[0-9a-f]+)", body)
        lookup = re.search(r"Direct firmware load for (?:qcom/)?(a630_sqe\.fw|a630_gmu\.bin|sm7150/google/sunfish/a615_zap\.mbn) failed with error (-?\d+)", body)
        if fault:
            unit, value = fault.groups()
            sid = int(value, 16) & 0xffff
            if unit == "15000000" and not ((sid ^ display) & ~mask):
                event = "display_stream_match"
            elif unit == "5040000" and sid == gpu:
                event = "gpu_stream_match"
            else:
                event = "other_stream"
            details["sid"] = sid
        elif "Unhandled context fault:" in body:
            event = "unclassified_fault"
        elif "bound 5000000.gpu " in body:
            event = "gpu_bound"
        elif lookup:
            event = "request_" + lookup.group(1).split("/")[-1]
            details["error"] = int(lookup.group(2))
        elif "failed to load a630_sqe.fw" in body:
            event = "sqe_lookup_exhausted"
            details.update({k: int(v) for k, v in
                            re.findall(r"(preferred|legacy|helper)=(-?\d+)", body)})
        elif "WARNING:" in body:
            event = "warning"
        else:
            continue
        counts[event] += 1
        first.setdefault(event, dict(sequence=seq, timestamp_us=int(stamp), **details))
    if previous is None:
        raise ValueError("no kmsg records")
    return dict(internal_gaps=gaps, counts=counts, first=first)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dtb", type=Path)
    parser.add_argument("kmsg", type=Path)
    args = parser.parse_args()
    with args.kmsg.open(errors="replace") as log:
        print(json.dumps(summarize(libfdt.Fdt(args.dtb.read_bytes()), log), indent=2))
