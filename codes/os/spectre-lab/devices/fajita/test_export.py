# SPDX-License-Identifier: GPL-3.0-only
from verify_export import FIXTURE, describe, pair
from frames import decode

log = b"KMSG_BEGIN\n6,0,1,-;example\nKMSG_END\n"
report = (b"FAJITA_LAB_BEGIN\nlab_stage=uboot-early-f8c04469\npayload=" +
          describe(FIXTURE) + b"\nlog=" + describe(log) + b"\n" +
          FIXTURE + b"FAJITA_LAB_END\n")
frames, remaining = decode(report + log)
assert not remaining and frames == [(b"FAJITA_LAB", report), (b"KMSG", log)]
pair(report, log)
for bad, data in [(report.replace(b"4097 ", b"4096 "), log),
                  (report.replace(FIXTURE, FIXTURE[::-1]), log),
                  (report, log.replace(b"example", b"changed")),
                  (report, log[:-1]), (report.replace(b"uboot", b"await"), log)]:
    try:
        pair(bad, data)
    except ValueError:
        continue
    raise AssertionError("invalid transfer accepted")
print("PASS USB report framing, byte count, payload, kernel hash, truncation and stage")
