"""Run the actual ARM64 shell against isolated observation fixtures."""
from pathlib import Path
import subprocess
import sys
import tempfile

qemu, busybox, script = sys.argv[1:]
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    source = Path(script).read_text()
    for prefix in ("/proc/", "/sys/", "/dev/"):
        source = source.replace(prefix, tmp + prefix)
    (root / "dev").mkdir()
    source = source.replace("> " + tmp + "/dev/kmsg", ">> " + tmp + "/dev/kmsg").replace(">" + tmp + "/dev/kmsg", ">> " + tmp + "/dev/kmsg")
    dt = root / "sys/firmware/devicetree/base/soc@0"
    (dt / "camss@acb3000").mkdir(parents=True)
    (dt / "camss@acb3000/status").write_bytes(b"disabled\0")
    (dt / "cci@ac4a000").mkdir()
    for i in range(2):
        (root / f"sys/class/video4linux/video{i}").mkdir(parents=True)
    subprocess.run([qemu, busybox, "sh", "-c", source], check=True, timeout=8)
    lines = (root / "dev/kmsg").read_text().splitlines()
    expected = ["camss@acb3000 status=disabled", "cci@ac4a000 status=okay",
                "video-codec@aa00000 status=missing", "video4linux count=2", "media count=0"]
    if lines != ["lab-observe " + item for item in expected]:
        raise ValueError(lines)
    print("PASS observation script on packaged ARM64 BusyBox")
