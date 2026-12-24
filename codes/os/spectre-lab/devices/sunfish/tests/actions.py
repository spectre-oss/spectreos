"""Check the SSH argument vector without a phone or a network connection."""
from pathlib import Path
from unittest.mock import patch
import runpy
import sys
import tempfile

client = runpy.run_path("scripts/connect.py")["main"]
with tempfile.TemporaryDirectory() as tmp:
    report = Path(tmp) / "report"
    report.write_text("test-only")
    for action in (None, "status", "fastboot", "reboot"):
        args = ["connect.py", "2-5", str(report), "--retry"]
        if action:
            args.extend(["--action", action])
        with patch.object(sys, "argv", args), patch.dict(client.__globals__, {
                "public_key": lambda frame: "test-key",
                "interface": lambda ports: "lab0",
        }), patch("subprocess.check_output", return_value=b'[{"dev":"lab0","prefsrc":"172.16.42.2"}]'), patch("subprocess.call", return_value=0) as call:
            assert client() == 0
            ssh, = call.call_args.args
            assert "StrictHostKeyChecking=yes" in ssh
            assert ssh[ssh.index("root@172.16.42.1")+1:] == (["/bin/labctl", action] if action else [])
print("Mock SSH shell, status, Fastboot and normal reboot dispatch passed")
