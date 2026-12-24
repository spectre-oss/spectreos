"""Exercise the RAM-only touchscreen retry against a private sysfs fixture."""
from pathlib import Path
import tempfile
import subprocess

source = Path("rootfs/retry-touch").read_text()
with tempfile.TemporaryDirectory() as work:
    root = Path(work)
    script = "dmesg() { cat log; }\n" + source.replace("/sys/", "./sys/")
    bus = root / "sys/bus/i2c"
    dev = bus / "devices/7-0049"
    (dev / "of_node").mkdir(parents=True)
    for bound, name, error, expected in [
        (False, "st,stmfts5", -110, True),
        (True, "st,stmfts5", -110, False),
        (False, "other", -110, False),
        (False, "st,stmfts5", -5, False),
    ]:
        link = dev / "driver"
        link.unlink(missing_ok=True)
        if bound:
            link.symlink_to(bus)
        (dev / "of_node/compatible").write_bytes(name.encode() + b"\0")
        (root / "log").write_text(f"stmfts 7-0049: probe with driver stmfts failed with error {error}\n")
        probe = bus / "drivers_probe"
        probe.write_text("")
        subprocess.run(["sh", "-c", script], cwd=root, check=True)
        assert probe.read_text() == ("7-0049\n" if expected else "")
print("Touch retry fixtures passed")
