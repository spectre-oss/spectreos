# SPDX-License-Identifier: GPL-2.0-only
"""Offline review of the Fajita Lab boot image. Never submits firmware."""
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import tempfile

import libfdt
from check import verify

ROOT = Path(__file__).resolve().parents[5]
LAB = ROOT / "dist/os/spectre-lab/fajita"
REV = "a867c0a1f40f635433ebfba772234fd41462c753"
IMAGE = "c744e83e4d392dd65b9622c34c534d05b08e44b5dda61f244e4898b42e45353a"
ZAP = "/soc@0/gpu@5000000/zap-shader"
NAME = "qcom/sdm845/OnePlus/enchilada/a630_zap.mbn"


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def profile(data):
    verify(data)
    dt = libfdt.Fdt(data)
    node = dt.path_offset(ZAP)
    require(dt.getprop(node, "firmware-name").as_str() == NAME, "unexpected ZAP path")
    mem = dt.node_offset_by_phandle(dt.getprop(node, "memory-region").as_uint32())
    require(mem == dt.path_offset("/reserved-memory/gpu@8c415000"), "unexpected reservation")
    require(bytes(dt.getprop(mem, "no-map")) == b"", "expected no-map")
    require(bytes(dt.getprop(mem, "reg")) == bytes.fromhex("000000008c4150000000000000002000"),
            "unexpected GPU reserved region")


def audit(image):
    require(sha256(image.read_bytes()).hexdigest() == IMAGE, "unreviewed boot image")
    subprocess.run(["sha256sum", "--quiet", "-c", "SHA256SUMS"], cwd=LAB, check=True)
    data = (LAB / "fajita.dtb").read_bytes()
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["unpack_bootimg", "--boot_img", image, "--out", tmp],
                       stdout=subprocess.DEVNULL, check=True)
        require((Path(tmp) / "kernel").read_bytes() ==
                (LAB / "kernel/arch/arm64/boot/Image.gz").read_bytes() + data,
                "image differs from kernel and DTB")
    profile(data)
    config = set((LAB / "kernel/.config").read_text().splitlines())
    for name in ("DRM_MSM", "QCOM_MDT_LOADER", "QCOM_PAS", "QCOM_SCM"):
        require(f"CONFIG_{name}=y" in config, name)
    symbols = {row.split()[-1] for row in (LAB / "kernel/System.map").read_text().splitlines()}
    for name in ("a6xx_zap_shader_init", "adreno_zap_shader_load", "qcom_mdt_load",
                 "qcom_pas_init_image", "qcom_pas_auth_and_reset", "qcom_scm_pas_auth_and_reset"):
        require(name in symbols, name)
    for path in ("gpu/drm/msm/adreno/a6xx_gpu.c", "gpu/drm/msm/adreno/adreno_gpu.c",
                 "soc/qcom/mdt_loader.c", "firmware/qcom/qcom_pas.c", "firmware/qcom/qcom_scm.c"):
        ref = subprocess.check_output(["git", "-C", ROOT / "codes/kernel", "show",
                                       f"{REV}:drivers/{path}"])
        require(ref == (LAB / "mainline/drivers" / path).read_bytes(), path)
    for key, value in (("firmware-name", b"unreviewed.mbn\0"), ("memory-region", bytes(4))):
        dt = libfdt.Fdt(data)
        dt.setprop(dt.path_offset(ZAP), key, value)
        try:
            profile(dt.as_bytearray())
        except (ValueError, libfdt.FdtException):
            continue
        raise ValueError(f"accepted altered {key}")
    print("PASS archived Fajita kernel, DTB, PAS symbols, pinned sources and two negative controls")
    print("Static evidence only. No signing authority or runtime ZAP verdict.")


if __name__ == "__main__":
    audit(Path(sys.argv[1]).resolve())
