"""Feed a simulated sysfs inventory through the host's actual ACM parser."""
from pathlib import Path
import runpy
import subprocess
import tempfile
import time
import sys

def simulate(name):
    return subprocess.check_output([sys.argv[1], name], text=True)


for case, value in (("on", 1), ("off", 0), ("legacy", -1), ("missing", -1)):
    output = simulate(case)
    assert "drm_configured=1080x2340,60Hz" in output
    assert f"drm_active={value}\n" in output
assert "drm_active" not in simulate("detached")
assert "drm_modes=overflow" in simulate("overflow")
assert "drm_available" not in simulate("overflow")
assert simulate("too_many") == "drm_connectors=overflow\n"
print("DRM fixtures passed")

receive = runpy.run_path("../spectre-nix/scripts/capture-sunfish-display.py")["receive"]
script = subprocess.check_output(["python3", "scripts/report.py"], text=True)
report = script[script.index("echo SUNFISH_DISPLAY_BEGIN"):script.index("} >/tmp/report")]
with tempfile.TemporaryDirectory() as work, tempfile.TemporaryFile() as output:
    root = Path(work)
    inputs = root / "class/input/input0"
    inputs.mkdir(parents=True)
    (inputs / "name").write_text("stmfts fixture\n")
    dt = root / "firmware/devicetree/base"
    dt.mkdir(parents=True)
    (dt / "compatible").write_bytes(b"google,sunfish\0qcom,sm7150\0")
    for node in ("ufshc@1d84000", "mmc@7c4000", "mmc@8804000"):
        p = dt / "soc@0" / node
        p.mkdir(parents=True)
        (p / "status").write_bytes(b"disabled\0")
    report = report.replace("/sys/class/input", "$sys/class/input")
    assert report.count("/init drm") == 1
    report = report.replace("/init drm", '"$helper" on')
    env = {"helper": sys.argv[1], "sys": work, "PATH": "/usr/bin:/bin"}
    subprocess.run(["sh", "-c", "dmesg() { return 1; }\nuname() { echo 7.4.0-lab; }\n" + report],
                   env=env, stdout=output, check=True)
    output.seek(0)
    frame = receive(output.fileno(), time.monotonic() + 2)
    assert "drm_dsi=2,6,1" in frame and "drm_active=1" in frame
    assert "drm_available=1080x2340,60Hz" in frame
    assert frame.count("=disabled\n") == 3
    assert "input=stmfts fixture\nSPECTRE_LAB_INVENTORY_END\n" in frame
    print("Synthetic Lab inventory passed ACM parsing")
