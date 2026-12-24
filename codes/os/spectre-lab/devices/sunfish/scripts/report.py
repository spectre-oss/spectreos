"""Reuse the display capture protocol in the RAM-only Lab."""
from pathlib import Path
import runpy
import sys

serial = sys.argv[1:] == ["--serial"]
touch = serial or sys.argv[1:] == ["--touch"]
ssh = touch or sys.argv[1:] == ["--ssh"]

probe = runpy.run_path("../spectre-nix/devices/pixel-4a/firmware/nfc/build-ram-probe.py")
print("export PATH=/bin\nsys=/sys\nmount -t configfs configfs /sys/kernel/config")
usb = probe["USB"]
if ssh:
    bind = probe["USB_BIND"]
    assert usb.endswith(bind)
    function = ('mkdir -p "$g/functions/acm.usb1"\n'
                'ln -s "$g/functions/acm.usb1" "$g/configs/c.1/acm.usb1"\n'
                if serial else Path("rootfs/ssh").read_text())
    usb = usb.removesuffix(bind) + function + bind
print(usb.replace("nfcprobe", "displayprobe").replace("NFC probe", "display probe"))
if ssh:
    print("start-ssh >/dev/kmsg 2>&1 &")
print("sleep 5")
if touch:
    print(Path("rootfs/retry-touch").read_text())
print("{")
report = probe["DISPLAY_REPORT"]
end = "echo SUNFISH_DISPLAY_END"
assert report.count(end) == 1
extra = Path("rootfs/lab").read_text()
if ssh:
    extra += 'if [ -s /run/host.pub ]; then cat /run/host.pub; else echo lab_host_key=unavailable; fi\n'
print(report.replace(end, extra + end))
print("""} >/tmp/report 2>/dev/null
cat /tmp/report >/dev/kmsg
if [ -c /dev/ttyGS0 ]; then cat /tmp/report >/dev/ttyGS0 & fi
""")
if touch:
    print("lab-view launcher </tmp/report | present || sleep 900")
else:
    print("sleep 240" if ssh else "sleep 12")
