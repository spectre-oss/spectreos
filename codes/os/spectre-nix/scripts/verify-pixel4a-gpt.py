#!/usr/bin/env python3
"""Check the nested Pixel 4a userdata GPT reported by sfdisk --json.

Run sfdisk --verify separately to check primary/backup GPT integrity.
"""

import json
import sys


def fail(message):
    raise SystemExit(f"Unexpected nested GPT: {message}")


if len(sys.argv) != 2 or sys.argv[1] not in {"--independent", "--legacy"}:
    raise SystemExit("usage: verify-pixel4a-gpt.py --independent|--legacy < sfdisk.json")

table = json.load(sys.stdin)["partitiontable"]
parts = table["partitions"]
if table.get("label") != "gpt" or table.get("sectorsize") != 4096:
    fail("expected a GPT with 4096-byte sectors")
if [(part.get("start"), part.get("size")) for part in parts] != [
    (2048, 122880), (124928, 28604406)
]:
    fail("partition geometry")

if sys.argv[1] == "--independent":
    if (table.get("id", "").lower() != "5f1cbbd8-38a3-4f3d-b897-f817d4d7e6a1"
            or table.get("firstlba") != 6 or table.get("lastlba") != 28729333):
        fail("independent disk header")
    expected = [
        ("c12a7328-f81f-11d2-ba4b-00a0c93ec93b",
         "2e0c195b-a3f0-4b9d-9f48-763e166f84c1", "SpectreOS ESP"),
        ("0fc63daf-8483-4772-8e79-3d69d8477de4",
         "e0b17a7f-9359-459f-9f5b-d091c5f8aca0", "SpectreOS root"),
    ]
    for part, (part_type, uuid, name) in zip(parts, expected):
        if (part.get("type", "").lower(), part.get("uuid", "").lower(),
                part.get("name")) != (part_type, uuid, name):
            fail(f"independent partition {name}")

print("Verified nested Pixel 4a GPT")
