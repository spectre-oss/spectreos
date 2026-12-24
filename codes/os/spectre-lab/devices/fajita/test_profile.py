# SPDX-License-Identifier: GPL-2.0-only
"""Mutate private DTB copies only, keeping the compiled artifact intact."""
from pathlib import Path
import sys
import libfdt
from check import verify

data = Path(sys.argv[1]).read_bytes()
verify(data)
for path, key, value in [
    ("/", "compatible", "oneplus,enchilada"),
    ("/remoteproc-adsp", "status", "okay"),
    ("/soc@0/usb@a6f8800/usb@a600000", "dr_mode", "host"),
    ("/", "model", "OnePlus 6"),
    ("/soc@0/ufshc@1d84000", "status", "okay"),
    ("/soc@0/phy@1d87000", "status", "okay"),
    ("/soc@0/mmc@8804000", "status", "okay"),
]:
    tree = libfdt.Fdt(data)
    tree.setprop_str(tree.path_offset(path), key, value)
    try:
        verify(tree.as_bytearray())
    except ValueError:
        continue
    raise RuntimeError(f"accepted invalid {path} {key}")
tree = libfdt.Fdt(data)
tree.delprop(tree.path_offset("/soc@0/usb@a6f8800/usb@a600000"), "snps,usb2-gadget-lpm-disable")
try:
    verify(tree.as_bytearray())
except libfdt.FdtException as exc:
    if exc.err != -libfdt.NOTFOUND:
        raise
else:
    raise RuntimeError("accepted missing USB2 gadget LPM quirk")
print("PASS eight board, storage, DSP and USB controls")
