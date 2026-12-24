"""Connect using the host key received on the supervised USB ACM port."""
import argparse
import base64
import ipaddress
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[6]
CLIENT = ROOT / "dist/os/spectre-lab/ssh/client/id_ed25519"
CAPTURE = ROOT / "codes/os/spectre-nix/scripts/capture-sunfish-display.py"
PHONE = "172.16.42.1"
HOST = "172.16.42.2"


def public_key(report):
    lines = report.splitlines()
    if (lines[:1] != ["SUNFISH_DISPLAY_BEGIN"] or lines[2:4] != ["google,sunfish", "qcom,sm7150"]
            or lines[-1] != "SUNFISH_DISPLAY_END" or "SPECTRE_LAB_INVENTORY_END" not in lines):
        raise ValueError("Unexpected Lab frame")
    for node in ("ufshc@1d84000", "mmc@7c4000", "mmc@8804000"):
        if [line for line in lines if line.startswith(node + "=")] != [node + "=disabled"]:
            raise ValueError("Missing disabled storage status")
    key, = [line.removeprefix("lab_host_key=") for line in lines if line.startswith("lab_host_key=")]
    kind, data = key.split(" ")
    raw = base64.b64decode(data, validate=True)
    if kind != "ssh-ed25519" or len(raw) != 51 or not raw.startswith(b"\0\0\0\x0bssh-ed25519\0\0\0 "):
        raise ValueError("Invalid Lab key")
    return key


def interface(ports):
    matches = []
    for path in Path("/sys/class/net").iterdir():
        if (path / "address").read_text().strip() != "02:53:55:4e:01:02":
            continue
        if any(parent.name in ports for parent in (path / "device").resolve().parents):
            matches.append(path.name)
    name, = matches
    return name


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("port", help="supervised USB topology name")
    parser.add_argument("report", type=Path, help="new capture file")
    parser.add_argument("--retry", action="store_true",
                        help="Use the private ACM report from this same uninterrupted boot")
    parser.add_argument("--action", choices=("status", "fastboot", "reboot"),
                        help="Run a single labctl action instead of opening a shell")
    args = parser.parse_args()
    capture = runpy.run_path(str(CAPTURE))
    ports = capture["checked_ports"](args.port)
    if args.retry:
        frame = args.report.read_text()
    else:
        frame = capture["capture"](args.port)
        with args.report.open("x") as f:
            f.write(frame)
    key = public_key(frame)
    name = interface(ports)
    route, = json.loads(subprocess.check_output(["ip", "-j", "route", "get", PHONE]))
    if route.get("dev") != name or route.get("prefsrc") != HOST:
        raise SystemExit(f"Expected {ipaddress.ip_interface(HOST + '/30')} on {name}")
    with tempfile.TemporaryDirectory() as tmp:
        known = Path(tmp) / "known_hosts"
        known.write_text(f"[{PHONE}]:2222 {key}\n")
        ssh = ["ssh", "-F", "/dev/null", "-p", "2222", "-i", CLIENT,
            "-B", name, "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
            "-o", "StrictHostKeyChecking=yes", "-o", f"UserKnownHostsFile={known}",
            "-o", "GlobalKnownHostsFile=/dev/null", "-o", "ConnectTimeout=5", f"root@{PHONE}"]
        if args.action:
            ssh.extend(["/bin/labctl", args.action])
        return subprocess.call(ssh)


if __name__ == "__main__":
    raise SystemExit(main())
