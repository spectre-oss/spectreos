# SPDX-License-Identifier: GPL-3.0-only
from pathlib import Path
import tempfile
import subprocess
import sys

source = Path(__file__).with_name("inventory.sh").read_text()
monitor = source.split("\nesac\n(\n")[1].split("\n) &")[0]
monitor = monitor.replace("/dev/kmsg", "messages").replace("sleep 1", ":")
monitor = monitor.replace("while :; do", "for state in \"$@\"; do echo \"$state\" > udc/state")
for state, retry in [("configured", 0), ("suspended", 0), ("not attached", 2),
                     ("default", 2), ("powered", 2), ("addressed", 2)]:
    with tempfile.TemporaryDirectory() as work:
        path = Path(work)
        (path / "udc").mkdir()
        subprocess.run([*sys.argv[1:], "sh", "-ec", "fixture=no\ng=.\nudc=udc\n" + monitor,
                        "test", *([state] * 16)], cwd=work, check=True)
        assert f"retry={retry}" in (path / "messages").read_text()
        assert (path / "udc/soft_connect").exists() == bool(retry)
print("PASS active, suspended and four incomplete enumeration controls")

with tempfile.TemporaryDirectory() as work:
    path = Path(work)
    (path / "udc").mkdir()
    fixture = monitor.replace('> "$udc/soft_connect"', '>> "$udc/soft_connect"')
    subprocess.run([*sys.argv[1:], "sh", "-ec", "fixture=yes\ng=.\nudc=udc\n" + fixture,
                    "test", *(["configured"] * 4 + ["suspended"] + ["configured"] * 12)],
                   cwd=work, check=True)
    assert (path / "udc/soft_connect").read_text() == "disconnect\nconnect\n"
print("PASS single controlled reconnect on a configured link")
