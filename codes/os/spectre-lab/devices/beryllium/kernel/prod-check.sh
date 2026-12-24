#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Assemble the exact spectre-nix pocoConfig, compile the production Image.gz +
# Tianma/EBBG DTBs against the patched mainline tree, verify critical config
# symbols & OID encoding, and pack a RAM-only prod-uboot-boot.img paired with
# the storage-disabled Lab DTB (beryllium.dtb) and lab.cpio.gz.
set -euo pipefail
cd "$(dirname "$0")"
root=$(realpath ../../../../../..)
out="$root/dist/os/spectre-lab/beryllium"
src="$out/mainline"
prod="$out/prod-kernel"
cfg_dir="$root/codes/os/spectre-nix/kernel/configs"

install -d "$prod" "$out/tools"
install -m 755 "$PWD/bc-shim.py" "$out/tools/bc"
export PATH="/usr/lib/llvm22/bin:$out/tools:$PATH"

if [[ ! -d "$src" ]]; then
    echo "ERROR: patched source missing at $src (run kernel.sh first)" >&2
    exit 1
fi
if [[ ! -f "$out/beryllium.dtb" || ! -f "$out/lab.cpio.gz" ]]; then
    echo "ERROR: Lab DTB or lab.cpio.gz missing in $out (run kernel.sh and init/initramfs.sh first)" >&2
    exit 1
fi

# 1. Assemble pocoConfig identically to codes/os/spectre-nix/common/kernel-builder.nix
poco_cfg="$prod/poco-f1.config"
{
    cat "$cfg_dir/base-aarch64.config"
    sed -e 's/=m$/=y/' -e '/^CONFIG_LOCALVERSION=/d' "$cfg_dir/sdm845.config"
    cat "$cfg_dir/common-nixos.config"
    cat "$cfg_dir/beryllium.config"
    cat "$cfg_dir/beryllium-fingerprint.config"
    cat "$cfg_dir/beryllium-ir.config"
} > "$poco_cfg"

# 2. Configure and build exact production Image.gz + Tianma/EBBG DTBs
build=(make -s -C "$src" O="$prod" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- LOCALVERSION= -j"${JOBS:-8}")
cp "$poco_cfg" "$prod/.config"
"${build[@]}" olddefconfig
"${build[@]}" Image.gz qcom/sdm845-xiaomi-beryllium-tianma.dtb qcom/sdm845-xiaomi-beryllium-ebbg.dtb

# 3. Verify critical resolved production config symbols & OID encoding
python3 - "$prod/.config" "$prod/lib/oid_registry_data.c" <<'PY'
from pathlib import Path
import sys

cfg = dict(
    line[7:].split("=", 1)
    for line in Path(sys.argv[1]).read_text().splitlines()
    if line.startswith("CONFIG_") and "=" in line
)
required = """
DRM_PANEL_NOVATEK_NT36672A DRM_PANEL_EBBG_FT8719 TOUCHSCREEN_NOVATEK_NVT_TS
VIDEO_QCOM_CAMSS VIDEO_IMX363 VIDEO_AK7375 VIDEO_OV7251
VIDEO_QCOM_VENUS SDM_VIDEOCC_845 QCOM_LMH
SND_SOC_TAS2559 SND_SOC_WCD934X SND_SOC_QDSP6_Q6VOICE_DAI GPIO_WCD934X SOUNDWIRE_QCOM
BATTERY_PMI8998_FG CHARGER_QCOM_SMB2 INPUT_QCOM_SPMI_HAPTICS
LEDS_QCOM_FLASH LEDS_QCOM_LPG RTC_DRV_PM8XXX
TEE_QSEECOM HW_RANDOM_QCOM ZRAM_BACKEND_ZSTD
SECURITY_APPARMOR SECURITY_LANDLOCK USB_CONFIGFS_ACM SCSI_UFS_QCOM
""".split()
bad = [k for k in required if cfg.get(k) != "y"]
if bad:
    raise SystemExit("ERROR: missing production config symbols: " + ", ".join(bad))
if cfg.get("CRYPTO_DEV_QCE") in ("y", "m"):
    raise SystemExit("ERROR: CRYPTO_DEV_QCE should be disabled (upstream BROKEN)")

oid_txt = Path(sys.argv[2]).read_text()
if "42, 134, 72, 134, 247, 13, 1, 7, 2" not in oid_txt:
    raise SystemExit("ERROR: OID_signed_data DER encoding missing in prod-kernel/lib/oid_registry_data.c")
print("PASS production Kconfig symbols and OID_signed_data encoding")
PY

# 4. Pack RAM-only prod-uboot-boot.img (production Image.gz + storage-disabled Lab DTB + lab.cpio.gz)
dtc="$out/kernel/scripts/dtc/dtc"
python3 "$PWD/check_dtb.py" "$dtc" "$out/beryllium.dtb"

python3 - "$out" "$prod" <<'PY'
import gzip, hashlib, os, struct, subprocess, sys
from pathlib import Path

out, prod = Path(sys.argv[1]), Path(sys.argv[2])
dtc = out / "kernel/scripts/dtc/dtc"
mkimage = out / "u-boot-build/tools/mkimage"
ubld = out / "u-boot-build"
work = prod / "fit-work"
work.mkdir(exist_ok=True)

dts_text = subprocess.check_output(
    [str(dtc), "-I", "dtb", "-O", "dts", str(out / "beryllium.dtb")],
    text=True, stderr=subprocess.DEVNULL,
)
chosen = '\n/ {\n\tchosen {\n\t\tbootargs = "console=tty0 rdinit=/init panic=12 loglevel=5 uboot_handoff=1 prod_kernel=1";\n\t};\n};\n'
(work / "prod-uboot.dts").write_text(dts_text + chosen)
subprocess.run(
    [str(dtc), "-I", "dts", "-O", "dtb", "-o", str(work / "prod-uboot.dtb"), str(work / "prod-uboot.dts")],
    check=True, stderr=subprocess.DEVNULL,
)
(work / "Image.gz").write_bytes((prod / "arch/arm64/boot/Image.gz").read_bytes())
(work / "lab.cpio.gz").write_bytes((out / "lab.cpio.gz").read_bytes())
(work / "payload.its").write_text('''/dts-v1/;
/ {
    description = "SpectreOS Production Poco F1 Kernel (RAM-only Lab DTB)";
    #address-cells = <1>;
    images {
        kernel {
            description = "Production ARM64 Linux 7.4.0-rc4 (pocoConfig)";
            data = /incbin/("Image.gz");
            type = "kernel"; arch = "arm64"; os = "linux";
            compression = "gzip"; load = <0xa0000000>; entry = <0xa0000000>;
            hash { algo = "sha256"; };
        };
        ramdisk {
            description = "RAM-only Lab initramfs";
            data = /incbin/("lab.cpio.gz");
            type = "ramdisk"; arch = "arm64"; os = "linux";
            compression = "none"; load = <0xa8000000>;
            hash { algo = "sha256"; };
        };
        fdt {
            description = "Beryllium Tianma storage-disabled Lab DTB";
            data = /incbin/("prod-uboot.dtb");
            type = "flat_dt"; arch = "arm64";
            compression = "none"; load = <0xa7000000>;
            hash { algo = "sha256"; };
        };
    };
    configurations {
        default = "prod-ram";
        prod-ram {
            description = "Production Image.gz + storage-disabled Lab DTB";
            kernel = "kernel"; ramdisk = "ramdisk"; fdt = "fdt";
        };
    };
};
''')
env = dict(**os.environ)
env["PATH"] = f"{dtc.parent}:{env.get('PATH', '')}"
subprocess.run([str(mkimage), "-f", "payload.its", "prod-lab.itb"], cwd=work, env=env, check=True)

template = (out / "boot.img").read_bytes()
uboot_kernel = gzip.compress((ubld / "u-boot-nodtb.bin").read_bytes(), mtime=0) + (ubld / "dts/dt.dtb").read_bytes()
fit_bytes = (work / "prod-lab.itb").read_bytes()
def align(n): return (n + 4095) // 4096 * 4096
header = bytearray(template[:4096])
for off, val in ((8, len(uboot_kernel)), (16, len(fit_bytes)), (24, 0), (40, 0)):
    struct.pack_into("<I", header, off, val)
d = hashlib.sha1()
for b in (uboot_kernel, fit_bytes, b""):
    d.update(b); d.update(struct.pack("<I", len(b)))
header[576:608] = d.digest() + bytes(12)
img = (
    bytes(header)
    + uboot_kernel + bytes(align(len(uboot_kernel)) - len(uboot_kernel))
    + fit_bytes + bytes(align(len(fit_bytes)) - len(fit_bytes))
)
if len(img) >= 64 * 1024 * 1024:
    raise SystemExit(f"prod-uboot-boot.img too large: {len(img)} bytes")
dst = out / "prod-uboot-boot.img"
dst.write_bytes(img)
print(f"PASS prod-uboot-boot.img ({len(img)} bytes, sha256={hashlib.sha256(img).hexdigest()})")
PY

# Clean up temporary FIT staging directory
rm -rf "$prod/fit-work"
