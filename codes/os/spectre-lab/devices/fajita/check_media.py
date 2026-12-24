"""Restrict a registration-only boot to the reviewed media config and DT."""
import sys
from pathlib import Path
import libfdt
from platform_inventory import walk


def options(path):
    return {s for s in path.read_text().splitlines() if s.startswith("CONFIG_")}


w = Path(sys.argv[1])
base = options(w / "platform-kernel/.config")
media = options(w / "media-kernel/.config")
additions = set("""INPUT_FF_MEMLESS I2C_QCOM_CCI MEDIA_SUPPORT MEDIA_SUPPORT_FILTER
MEDIA_SUBDRV_AUTOSELECT MEDIA_CAMERA_SUPPORT MEDIA_PLATFORM_SUPPORT VIDEO_DEV
MEDIA_CONTROLLER VIDEO_V4L2_I2C VIDEO_V4L2_SUBDEV_API V4L2_FWNODE V4L2_ASYNC
V4L2_CCI V4L2_CCI_I2C MEDIA_PLATFORM_DRIVERS V4L_PLATFORM_DRIVERS VIDEO_QCOM_CAMSS
VIDEOBUF2_CORE VIDEOBUF2_V4L2 VIDEOBUF2_MEMOPS VIDEOBUF2_DMA_SG MEDIA_HIDE_ANCILLARY_SUBDRV
VIDEO_CAMERA_SENSOR VIDEO_CAMERA_LENS GENERIC_PHY_MIPI_DPHY PHY_QCOM_MIPI_CSI2
FAJITA_SENSOR_CHECK SDM_CAMCC_845""".split())
delta = media ^ (base | {f"CONFIG_{k}=y" for k in additions})
if delta:
    raise SystemExit(f"Unexpected media configuration {delta}")
blocked = {b"qcom,spmi-haptics", b"qcom,pmi8998-haptics", b"sony,imx371",
           b"sony,imx376", b"sony,imx376k", b"sony,imx519", b"onnn,lc898217xc",
           b"qcom,sdm845-camss"}
tree = libfdt.Fdt((Path(sys.argv[2]) if len(sys.argv) > 2 else w / "fajita.dtb").read_bytes())
front = sys.argv[3:] in (["--front-id"], ["--aux-id"], ["--main-id"], ["--dual-id"])
if front:
    import check_front
    check_front.verify(tree)
for path, enabled, props in walk(tree):
    if front and path in check_front.allowed:
        continue
    if enabled and (blocked.intersection(props.get("compatible", b"").split(b"\0"))
                    or "/cci@ac4a000/i2c-bus@" in path and "compatible" in props):
        raise SystemExit(f"Unexpected hardware endpoint {path}")
print(f"PASS validated endpoints {sorted(check_front.allowed)}" if front else "PASS media config, no enabled camera endpoints, CAMSS or haptic motor")
