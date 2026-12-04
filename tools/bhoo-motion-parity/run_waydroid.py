"""Install the fixture and receive its lossless Android Canvas atlas from Waydroid."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import threading

from build_android import build
from scenes import CASES, SIZE, STEPS

PACKAGE = "org.spectreos.motionparity"


def capture(output):
    output.mkdir(parents=True, exist_ok=True)
    (output / "cases.json").write_text(json.dumps({"size": SIZE, "steps": STEPS, "cases": list(CASES)}))
    status = subprocess.check_output(["waydroid", "status"], text=True)
    guest_ip = next((line.split()[-1] for line in status.splitlines() if line.startswith("IP address:")), "")
    if not guest_ip or guest_ip == "UNKNOWN":
        raise RuntimeError("Waydroid must be running with an IP address")
    links = json.loads(subprocess.check_output(["ip", "-j", "-4", "addr", "show", "waydroid0"], text=True))
    bind_ip = links[0]["addr_info"][0]["local"]
    upload_path = "/" + secrets.token_urlsafe(24)
    received = threading.Event()

    class Receiver(BaseHTTPRequestHandler):
        def do_POST(self):
            if self.path != upload_path or self.client_address[0] != guest_ip:
                self.send_error(404)
                return
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size < 4 * 1024 * 1024:
                self.send_error(413)
                return
            data = self.rfile.read(size)
            if not data.startswith(b"\x89PNG\r\n\x1a\n") or len(data) != size:
                self.send_error(400)
                return
            (output / "waydroid.png").write_bytes(data)
            self.send_response(204)
            self.end_headers()
            received.set()

    with tempfile.TemporaryDirectory(prefix="bhoo-motion-parity-android-") as work:
        with ThreadingHTTPServer((bind_ip, 0), Receiver) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                apk = build(Path(work), output / "deps", f"http://{bind_ip}:{server.server_port}{upload_path}")
                subprocess.run(["waydroid", "app", "install", apk], check=True)
                subprocess.run(["waydroid", "app", "launch", PACKAGE], check=True)
                if not received.wait(25):
                    raise RuntimeError("Waydroid did not export an atlas. Check the fixture window and container networking.")
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    capture(Path(sys.argv[1]).resolve())
