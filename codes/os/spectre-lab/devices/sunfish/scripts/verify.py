"""Check the packed RAM diagnostic and its linked boot payload offline."""
import gzip
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import libfdt

build, kernel, abl = map(Path, sys.argv[1:4])
image = Path(sys.argv[4]) if len(sys.argv) > 4 else build / "boot.img"
if not __debug__:
    raise RuntimeError("Image checks require Python assertions")
uboot = build / "uboot"
with tempfile.TemporaryDirectory() as work:
    subprocess.run(["unpack_bootimg", "--boot_img", image, "--out", work], check=True)
    unpack = Path(work)
    assert (unpack / "dtb").read_bytes() == abl.read_bytes()
    payload = (unpack / "kernel").read_bytes()
    efi = (unpack / "ramdisk").read_bytes()
assert efi == (kernel / "vmlinuz").read_bytes()
control = (uboot / "dts/dt.dtb").read_bytes()
assert payload.endswith(control)
raw = gzip.decompress(payload[:-len(control)])
assert raw == (uboot / "u-boot.bin").read_bytes()
if sys.argv[5:] == ["--direct-lab"]:
    assert b"bootcmd=echo LAB_VERIFY_KERNEL; sunfish_ram; echo LAB_BOOT_RETURNED; reset\0" in raw
    assert b"bootcmd=usb_acm_heartbeat" not in raw
else:
    assert not sys.argv[5:]
    assert b"bootcmd=usb_acm_heartbeat 5 before; sunfish_ram; usb_acm_heartbeat 5 returned; reset\0" in raw
nm = subprocess.check_output(["aarch64-linux-gnu-nm", "-n", uboot / "u-boot"], text=True)
symbols = {n: int(a, 16) for a, t, n in (line.split() for line in nm.splitlines() if len(line.split()) == 3)}
dtb = (uboot / "sunfish-linux.dtb").read_bytes()
tree = libfdt.Fdt(dtb)
assert tree.getprop(0, "compatible").as_stringlist()[0] == "google,sunfish"
for node in ("ufshc@1d84000", "mmc@7c4000", "mmc@8804000"):
    assert tree.getprop(tree.path_offset("/soc@0/" + node), "status").as_str() == "disabled"
for name, data in {
    "sunfish_kernel": len(efi).to_bytes(4, "big") + hashlib.sha256(efi).digest(),
    "sunfish_initrd": ((build if build.name in ("touch", "serial") else build.parent) / "lab.cpio.gz").read_bytes(),
    "sunfish_fdt": dtb,
}.items():
    start = symbols[name] - symbols["__image_copy_start"]
    assert start >= 0 and raw[start:start + len(data)] == data, name
    if name != "sunfish_fdt":
        assert symbols[name + "_end"] - symbols[name] == len(data)
    print("verified", name, len(data))
