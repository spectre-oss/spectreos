"""Audit the #112 half-width diagnostic without crediting eight bars."""
from verify_bars import verify, audit, Path, sys, re


def window(log):
    verify(log, (371,))
    expected = ["bars 376 format=2592x1940 code=300f",
                "imx376 17-0010: bars verified before stream", "bars window=1"]
    for i in range(3):
        expected.append(f"bars 376 seq={i} error=0 pitch=3248 bytes=6301120 padded=0 tight=0")
    expected += ["bars 376 ready=1 validated=0 stopped=1", "bars-exit 376 1"]
    expected.extend(f"bars-power 376 {dev} suspended" for dev in
                    ("acb3000.camss","16-0010","17-0010"))
    if any(log.count(";"+m+"\n")!=1 for m in expected):
        raise ValueError("incomplete half-width trial")
    positions = [log.index(";"+m+"\n") for m in expected]
    if positions!=sorted(positions) or re.findall(r";bars 376 mosaic=(.*)$",log,re.M)!=["-4"]*3:
        raise ValueError("incorrect order or tile count")


if __name__=="__main__":
    folder=Path(sys.argv[1])
    audit(folder,False)
    window(sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text())
    print("Front passed eight bars. Auxiliary matched four native-width bars only.")
