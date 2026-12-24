# SPDX-License-Identifier: GPL-3.0-only
from frames import coverage, decode

report = b"FAJITA_LAB_BEGIN\nmodel=OnePlus 6T\nFAJITA_LAB_END\n"
log = b"KMSG_BEGIN\n6,17,100,-;hello\n6,18,101,-;ready\nKMSG_END\n"
combined = (report + log).replace(b"\n", b"\r\n")
expected = [(b"FAJITA_LAB", report), (b"KMSG", log)]
for i in range(len(combined) + 1):
    before, remainder = decode(combined[:i])
    after, remainder = decode(remainder + combined[i:])
    assert before + after == expected and not remainder
assert decode(log[:-9])[0] == []
assert decode(log[:-9] + b"\n" + report + log)[0] == expected
assert coverage(log) == (17, 18, 0)
assert coverage(log.replace(b",18,", b",20,")) == (17, 20, 1)
print("PASS split frames, interrupted replay, CRLF and sequence gaps")
