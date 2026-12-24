"""Audit the compiled Fajita sound links and the isolated Lab configuration."""
import sys
import struct
from pathlib import Path
import libfdt
from platform_inventory import walk


def check(tree):
    nodes={p: props for p, enabled, props in walk(tree)}
    active={p for p, enabled, _ in walk(tree) if enabled}
    apr="/remoteproc-adsp/glink-edge/apr/service@"
    codec="/soc@0/slim-ngd@171c0000/slim@1/codec@1,0"
    if "/remoteproc-adsp" in active or "/sound" not in active or codec not in active:
        raise ValueError("unexpected DSP or sound status")
    if nodes[codec]["compatible"]!=b"slim217,250\0":
        raise ValueError("unexpected codec")
    sound=nodes["/sound"]
    if sound["model"]!=b"OnePlus 6T\0" or sound["compatible"]!=b"qcom,sdm845-sndcard\0":
        raise ValueError("unexpected sound card")
    routes=["RX_BIAS","MCLK"]
    for i,bias in enumerate([3,2,4,1,3],1):
        routes.extend([f"AMIC{i}",f"MIC BIAS{bias}"])
    if sound["audio-routing"]!=("\0".join(routes)+"\0").encode():
        raise ValueError("unexpected mic routing")
    for i in range(1,5):
        if nodes[codec][f"qcom,micbias{i}-microvolt"]!=struct.pack(">I",2700000):
            raise ValueError("unexpected microphone bias")
    def dai(p,index):
        return nodes[p]["phandle"]+struct.pack(">I",index)
    expected={f"mm{i+1}":(f"MultiMedia{i+1}",dai(apr+"7/dais",i),None) for i in range(6)}
    for link,name,i in [("slim","Playback 1",0),("slimcap","Capture 1",1),
                        ("slim2","Playback 2",2),("slimcap2","Capture 2",3),
                        ("slimcap3","Capture 3",5)]:
        expected[link]=("SLIM "+name,dai(apr+"4/dais",i+2),dai(codec,i))
    if {p for p in active if p.startswith("/sound/") and p.count("/")==2} != {
            "/sound/"+key+"-dai-link" for key in expected}:
        raise ValueError("unexpected sound links")
    for key,(name,cpu,endpoint) in expected.items():
        path="/sound/"+key+"-dai-link"
        if nodes[path]["link-name"]!=name.encode()+b"\0" or nodes[path+"/cpu"]["sound-dai"]!=cpu:
            raise ValueError(path)
        if endpoint and (nodes[path+"/codec"]["sound-dai"]!=endpoint or
                         nodes[path+"/platform"]["sound-dai"]!=nodes[apr+"8/routing"]["phandle"]):
            raise ValueError(path)
    print("PASS six ASM front ends, five AFE/ADM codec links, mic routing, no speaker link, ADSP off")


if __name__=="__main__":
    w=Path(sys.argv[1])
    def options(p):
        return {s for s in p.read_text().splitlines() if s.startswith("CONFIG_")}
    delta=options(w/"audio-kernel/.config") ^ (options(w/"platform-kernel/.config") | options(Path(__file__).with_name("audio.config")))
    if delta:
        raise SystemExit(f"Audio configuration mismatch {delta}")
    check(libfdt.Fdt((Path(sys.argv[2]) if len(sys.argv)>2 else w/"fajita.dtb").read_bytes()))
