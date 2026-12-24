# SPDX-License-Identifier: GPL-3.0-only
from verify_input_fs import missing_events

full = dict(profiles="7", lids="3", presses="7", ups="7", touches="2",
            releases="2", moves="1")
assert not missing_events(full)
for field in ("profiles", "lids", "presses", "ups"):
    mask = int(full[field])
    for value in range(mask):
        missing = missing_events(dict(full, **{field: str(value)}))
        assert len(missing) == (mask ^ value).bit_count()
    for invalid in (-1, mask + 1):
        try:
            missing_events(dict(full, **{field: str(invalid)}))
        except ValueError:
            continue
        raise AssertionError(field)
assert missing_events(dict(full, profiles="6", lids="0")) == [
    "silent", "cover open", "cover closed"]
for field in ("touches", "moves", "releases"):
    assert missing_events(dict(full, **{field: "0"}))
print("PASS input masks, ranges and touch balance")
