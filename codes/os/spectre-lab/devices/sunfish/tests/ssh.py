import gzip
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

out = Path(sys.argv[1]).resolve()
archive = gzip.decompress((out / "lab.cpio.gz").read_bytes())
assert (out / "client/id_ed25519").read_bytes() not in archive
assert b"PRIVATE KEY-----" not in archive
with tempfile.TemporaryDirectory() as tmp:
    subprocess.run(["cpio", "-id", "--quiet"], cwd=tmp, input=archive, check=True)
    d = Path(tmp)
    pub = (d / "root/.ssh/authorized_keys").read_bytes()
    assert pub == (out / "client/authorized_keys").read_bytes()
    assert not (d / "run/hostkey").exists()
    for app in ("ip", "dropbear", "dropbearkey", "sh", "insmod", "rmmod"):
        assert (d / "bin" / app).is_file()
    for script in ("lab", "bin/start-ssh"):
        subprocess.run(["sh", "-n", d / script], check=True)
    script = (d / "lab").read_text()
    assert script.index("functions/ncm.usb0") < script.index("/UDC") < script.index("start-ssh")
    assert script.index("functions/acm.usb0") < script.index("/UDC")
    for member in ("bin/lab-view", "etc/Manrope-OFL.txt"):
        assert (d / member).read_bytes() == (out.parent / Path(member).name).read_bytes()
    assert (d / "bin/dropbear").read_bytes() == (out / "dropbearmulti").read_bytes()
    assert b"Disable password logins" not in (d / "bin/dropbear").read_bytes()
    assert b"interface to bind on" in (d / "bin/dropbear").read_bytes()
client = runpy.run_path("scripts/connect.py")
assert client["CLIENT"] == out / "client/id_ed25519"
key = " ".join(pub.decode().split()[:2])
frame = f"""SUNFISH_DISPLAY_BEGIN
7.4.0-rc4-sunfish-lab+
google,sunfish
qcom,sm7150
ufshc@1d84000=disabled
mmc@7c4000=disabled
mmc@8804000=disabled
SPECTRE_LAB_INVENTORY_END
lab_host_key={key}
SUNFISH_DISPLAY_END
"""
check = client["public_key"]
assert check(frame) == key
for bad in (frame.replace(key, "unavailable"), frame.replace("disabled", "okay"),
            frame.replace("google,sunfish", "unknown"), frame.replace(key, key+"\nlab_host_key="+key),
            frame.replace(key, "ssh-ed25519 YWJj")):
    try:
        check(bad)
    except ValueError:
        continue
    raise AssertionError("Invalid frame accepted")
print("USB archive, client identity, public key and five negative fixtures passed")
