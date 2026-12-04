#!/usr/bin/env python3
"""Check the Poco F1 kernel DTS firmware requests against the pinned beryllium bundle.

Reads `arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-common.dtsi` directly from
the unified `codes/kernel` git submodule and verifies every requested `.mbn` and
sensor config file exists in `devices/poco-f1/firmware/beryllium.tar.gz`.
"""
from pathlib import Path
import re
import tarfile

root = Path(__file__).resolve().parents[1]
dts_file = root.parents[1] / "kernel/arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-common.dtsi"
fw_tar = root / "devices/poco-f1/firmware/beryllium.tar.gz"

if not dts_file.is_file():
    raise SystemExit(
        f"Missing Poco F1 DTS at {dts_file}. Initialize submodule: git submodule update --init codes/kernel"
    )

source = dts_file.read_text()
requested = set(re.findall(r'"(qcom/sdm845/[^"]+\.mbn)"', source))
if not requested:
    raise SystemExit("No Poco F1 remote-processor firmware requests found")

with tarfile.open(fw_tar, "r|gz") as archive:
    available = {"/".join(member.name.split("/")[1:]) for member in archive if member.isfile()}

missing = sorted(path for path in requested if "lib/firmware/" + path not in available)
sensor_root = "usr/share/qcom/sdm845/Xiaomi/beryllium"
sensor_files = [
    sensor_root + "/sensors/config/sdm845_tmd2725.json",
    sensor_root + "/sensors/config/config_list.txt",
]
missing += [path for path in sensor_files if path not in available]
if missing:
    raise SystemExit("Firmware missing for kernel: " + ", ".join(missing))
print(f"Poco F1 firmware paths: all {len(requested)} kernel requests satisfied")
print("Poco F1 sensor configuration: TMD2725 and configuration list present")
