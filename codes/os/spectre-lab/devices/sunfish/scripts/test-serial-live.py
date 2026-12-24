"""Opt-in smoke test for one attached serial Lab. Uses only guest RAM."""
from pathlib import Path
import subprocess


def main():
    client = Path(__file__).with_name("lab-serial").resolve()
    result = subprocess.run([client, "echo out; echo err >&2; exit 37"],
                            timeout=20, capture_output=True)
    if (result.returncode, result.stdout, result.stderr) != (37, b"out\n", b"err\n"):
        raise SystemExit("Command stream or exit status mismatch")
    data = bytes(range(256)) * 256
    result = subprocess.run([client, "cat"], input=data, capture_output=True,
                            timeout=20, check=True)
    if result.stdout != data:
        raise SystemExit("Binary round trip mismatch")
    print("PASS command streams, exit status, reconnect and 64 KiB round trip")


if __name__ == "__main__":
    main()
