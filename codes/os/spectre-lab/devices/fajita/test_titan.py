"""Test ordering evidence without a device or private traces."""
from verify_titan import trace

ordered = """6,10,12000,-;titan-lab ordered=1 cci=1 gcc=1 link=1
6,20,22000,-;titan-lab begin ordered=1
6,21,23000,-;titan-lab released bound=1
"""
assert trace(ordered, True) == ([(22000, 23000, 1)], [])
for case in ("link=0", "cci=0", "gcc=0", "bound=0"):
    old = case[:-1] + "1"
    try:
        trace(ordered.replace(old, case), True)
    except ValueError:
        continue
    raise AssertionError(case)
assert trace(ordered + "4,22,24000,-;titan_top_gdsc status stuck at 'off'\n", True)[1]
control = ordered.replace("ordered=1", "ordered=0").replace("link=1", "link=0")
assert trace(control.replace("6,20,", "6,16,17000,-;titan-lab lookup=-517\n6,20,"), False)[1]
print("PASS link, supplier, bind, timeout and deferred provider controls")
