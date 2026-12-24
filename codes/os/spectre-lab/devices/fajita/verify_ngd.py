"""Differentiate SLIMbus proxy ordering from disabled Q6ASM."""
import re
import sys
from pathlib import Path
from verify_audio import audit, verify


def compare(before,after):
    for log in (before,after):
        verify(log)
        if log.count("msm-snd-sdm845: MultiMedia1: error getting cpu dai name")!=1:
            raise ValueError("unexpected physical DAI state")
    failures=re.findall(r"qcom,slim-ngd\.1: Failed to create device link \(0x180\) with supplier (\S+) for /soc@0/slim-ngd@171c0000/slim@1/codec@1,0",before)
    if sorted(failures)!=sorted(["3400000.pinctrl","pm8998-smps4"]+["179c0000.rsc:clock-controller"]*2):
        raise ValueError("missing baseline failures")
    if re.search(r"slim-ngd.*Failed to create device link|ngd-lab controller registration",after):
        raise ValueError("unexpected SLIMbus state")
    if after.count("ngd-lab QMI lookup registration=0\n")!=1:
        raise ValueError("QMI lookup not confirmed")
    for i in (1,2):
        if after.count(f";bindings {i} bus/slimbus/devices present=yes count=0\n")!=1:
            raise ValueError("unexpected SLIMbus devices")
        if after.count(f";ngd-state {i} bound=1 runtime=suspended\n")!=1:
            raise ValueError("missing bound controller state")


if __name__=="__main__":
    logs=[]
    for path in sys.argv[1:]:
        folder=Path(path)
        audit(folder,False)
        logs.append(sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text())
    compare(*logs)
    print("PASS four proxy failures resolved, QMI lookup registered, Q6ASM still deferred")
