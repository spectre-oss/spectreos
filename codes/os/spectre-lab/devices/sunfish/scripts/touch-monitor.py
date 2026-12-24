"""Read the supervised ACM inventory followed by aggregate touch counters."""
import os
from pathlib import Path
import re
import runpy
import select
import sys
import termios
import time
import tty

client = runpy.run_path(str(Path(__file__).with_name("connect.py")))
probe = runpy.run_path(str(client["CAPTURE"]))
port, folder = sys.argv[1:]
ports = probe["checked_ports"](port)
frame = probe["capture"](port)
client["public_key"](frame)
with (Path(folder) / "report").open("x") as f:
    f.write(frame)
print("Lab inventory verified", flush=True)
node, = [n for n in Path("/sys/class/tty").glob("ttyACM*")
         if any(probe["matches"](n, p) for p in ports)]
fd = os.open("/dev/" + node.name, os.O_RDONLY | os.O_NOCTTY | os.O_NONBLOCK | os.O_NOFOLLOW)
dev = os.fstat(fd).st_rdev
if ((node / "dev").read_text().strip() != f"{os.major(dev)}:{os.minor(dev)}"
        or not any(probe["matches"](node, p) for p in ports)):
    raise SystemExit("ACM identity changed")
tty.setraw(fd, termios.TCSANOW)
buf = b""
last = None
start = time.monotonic()
while time.monotonic() - start < 935:
    if not select.select([fd], [], [], 5)[0]:
        continue
    data = os.read(fd, 1024)
    if not data:
        break
    buf += data
    while b"\n" in buf:
        line, buf = buf.split(b"\n", 1)
        line = line.rstrip(b"\r")
        if line != last and re.fullmatch(rb"LAB_TOUCH display=(kms|fb0) input=(stmfts|missing) contacts=\d+ moves=\d+ lifts=\d+(?: frames=\d+)?(?: key=[01] off=[01] crtc=-?\d+ bl=-?\d+ toggles=\d+ errors=\d+)?(?: page=-?\d+ scroll=\d+)?(?: layout=(?:list|grid))?(?: selected=-?\d+ up=\d+ down=\d+)?(?: trace=[01])?(?: menu=-?[0-3])?(?: torch=-?[01])?", line):
            print(round(time.monotonic()-start, 1), line.decode(), flush=True)
            last = line
    buf = buf[-256:]
