"""Negative controls for the compiled audio topology."""
import sys
from pathlib import Path
import libfdt
from check_audio import check

data=Path(sys.argv[1]).read_bytes()
check(libfdt.Fdt(data))
for path,key in [("/sound","model"),("/sound","audio-routing"),
                 ("/sound/mm3-dai-link/cpu","sound-dai"),
                 ("/sound/slim-dai-link/platform","sound-dai"),
                 ("/sound/slimcap3-dai-link/codec","sound-dai"),
                 ("/soc@0/slim-ngd@171c0000/slim@1/codec@1,0","qcom,micbias4-microvolt"),
                 ("/remoteproc-adsp","status")]:
    tree=libfdt.Fdt(data)
    tree.setprop(tree.path_offset(path),key,b"okay\0" if key=="status" else bytes(4))
    try:
        check(tree)
    except ValueError:
        continue
    raise SystemExit(f"Accepted invalid {path} {key}")
print("PASS seven negative controls")
