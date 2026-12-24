"""Audit virtual PCM independently of physical audio."""
from pathlib import Path
import re
import sys
from verify_peripherals import samples, audit

modes=[(48000,2,16),(44100,2,16),(16000,1,16),(8000,1,16),(48000,2,24),(48000,4,24)]


def verify(log):
    (groups,_),_=samples(log)
    if ("class/sound","yes","0") in groups or not any(g=="class/sound" and present=="yes" and int(count)>0 for g,present,count in groups):
        raise ValueError("missing ALSA registration")
    expected=["audio-driver platform/msm-snd-sdm845","audio-driver platform/wcd934x-codec",
              "audio-driver slimbus/wcd934x-slim","audio-card card0 Loopback"]
    expected.extend(f"pcm-pass rate={rate} channels={channels} bits={bits} frames=2048 offset=0"
                    for rate,channels,bits in modes)
    expected.extend(["pcm-complete","pcm-result 0"])
    actual=re.findall(r";((?:audio-|pcm-).*)$",log,re.M)
    if actual!=expected or "WARNING:" in log or "BUG:" in log:
        raise ValueError(f"PCM or registration mismatch {actual}")


if __name__=="__main__":
    folder=Path(sys.argv[1])
    audit(folder,False)
    log=sorted(folder.glob("snapshot-*.kmsg"))[-1].read_text()
    verify(log)
    for marker in ["card0 Loopback","wcd934x-codec","offset=0","pcm-result 0","frames=2048","rate=44100"]:
        try:
            verify(log.replace(marker,"invalid",1))
        except ValueError:
            continue
        raise SystemExit(f"accepted invalid {marker}")
    print("PASS six virtual PCM modes, driver registration and six negative controls")
