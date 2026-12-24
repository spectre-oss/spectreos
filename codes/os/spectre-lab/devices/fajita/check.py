# SPDX-License-Identifier: GPL-2.0-only
"""Validate the compiled OnePlus 6T Lab tree without contacting a phone."""
from pathlib import Path
import sys
import libfdt


def verify(data):
    tree = libfdt.Fdt(data)
    if tree.getprop(0, "compatible").as_stringlist() != ["oneplus,fajita", "qcom,sdm845"]:
        raise ValueError("expected OnePlus 6T (fajita) on SDM845")
    if tree.getprop(0, "model").as_str() != "OnePlus 6T":
        raise ValueError("unexpected board model")
    for node in ("/remoteproc-adsp", "/remoteproc-cdsp", "/soc@0/remoteproc@4080000",
                 "/soc@0/remoteproc@5c00000", "/soc@0/ipa@1e40000",
                 "/soc@0/video-codec@aa00000", "/soc@0/ufshc@1d84000",
                 "/soc@0/phy@1d87000", "/soc@0/mmc@8804000"):
        offset = tree.path_offset(node)
        if tree.getprop(offset, "status").as_str() != "disabled":
            raise ValueError(f"{node} must be disabled")


    pon = tree.path_offset("/soc@0/spmi@c440000/pmic@0/pon@800")
    if tree.getprop(pon, "mode-bootloader").as_uint32() != 2:
        raise ValueError("unexpected PM8998 reboot mode")
    usb = tree.path_offset("/soc@0/usb@a6f8800/usb@a600000")
    if bytes(tree.getprop(usb, "snps,usb2-gadget-lpm-disable")) != b"":
        raise ValueError("expected Fajita USB2 gadget LPM quirk")
    if tree.getprop(usb, "dr_mode").as_str() != "peripheral":
        raise ValueError("expected USB peripheral mode")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).read_bytes())
    print("PASS OnePlus 6T DTB, UFS controller, UFS PHY and SDHC disabled")
