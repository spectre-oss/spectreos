#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Build opt-in RAM-only firmware-assisted Lab image (output strictly in dist/).
# Storage (UFS/SDHC) and cellular modem (mss_pil/ipa/slpi_pas) remain DISABLED.
set -euo pipefail
cd "$(dirname "$0")"
lab_dev=$(realpath ..)
root=$(realpath ../../../../../..)
out="$root/dist/os/spectre-lab/beryllium"
fwout="$out/fw-trial"
src="$out/mainline"
dtc="$out/kernel/scripts/dtc/dtc"
mkimage="$out/u-boot-build/tools/mkimage"
fw_tar="$root/codes/os/spectre-nix/devices/poco-f1/firmware/beryllium.tar.gz"
fw_sha="$root/codes/os/spectre-nix/devices/poco-f1/firmware/SHA256SUMS"

rm -rf "$fwout"
mkdir -p "$fwout"/{initrd,unpack,work}

# 1. Verify local firmware archive digest
(cd "$(dirname "$fw_tar")" && sha256sum --quiet -c "$(basename "$fw_sha")")

# 2. Build fw-lab.dtb (enables venus, adsp_pas, cdsp_pas; keeps UFS/SDHC/MSS/IPA/SLPI disabled)
cc -E -P -nostdinc -undef -D__DTS__ -x assembler-with-cpp \
  -I"$src/arch/arm64/boot/dts/qcom" -I"$src/scripts/dtc/include-prefixes" \
  "$lab_dev/kernel/fw-lab.dts" -o "$fwout/fw-lab.dts"
"$dtc" -I dts -O dtb -o "$fwout/fw-lab.dtb" "$fwout/fw-lab.dts" 2>/dev/null

# Verify storage/modem/SLPI nodes remain disabled and Venus/ADSP/CDSP are enabled!
python3 - "$dtc" "$fwout/fw-lab.dtb" "$lab_dev/kernel" <<'PY'
import subprocess, sys
sys.path.insert(0, sys.argv[3])
from check_dtb import node_block

dts = subprocess.check_output([sys.argv[1], "-I", "dtb", "-O", "dts", sys.argv[2]], text=True, stderr=subprocess.DEVNULL)
for pat in (
    r"\bufshc@1d84000\b",
    r"\bphy@1d87000\b",
    r"\bmmc@8804000\b",
    r"\bremoteproc@4080000\b",
    r"\bipa@1e40000\b",
    r"\bremoteproc@5c00000\b",
):
    blk = node_block(dts, pat)
    if 'status = "disabled";' not in blk:
        raise SystemExit(f"ERROR: {pat} is not disabled in fw-lab.dtb")
for pat in (
    r"\bvideo-codec@aa00000\b",
    r"\bremoteproc-adsp\b",
    r"\bremoteproc-cdsp\b",
):
    blk = node_block(dts, pat)
    if 'status = "okay";' not in blk:
        raise SystemExit(f"ERROR: {pat} is not enabled in fw-lab.dtb")
PY
echo "PASS fw-lab.dtb storage/modem/SLPI isolation & Venus/ADSP/CDSP enablement verified"

# 3. Pack minimal RAM initramfs with selected firmware files ONLY (no modem.mbn, no usr/share/)
mkdir -p "$fwout/initrd"/{bin,dev,sys,proc,tmp,run,lib/firmware/qcom/sdm845/Xiaomi/beryllium,lib/firmware/qca,lib/firmware/ath10k/WCN3990/hw1.0}
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    lab-init.c ../../../common/init/drm.c -o "$fwout/initrd/init"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    fw-probe.c -o "$fwout/initrd/bin/fw-probe"

tar -xzf "$fw_tar" -C "$fwout/unpack" --strip-components=1
fw_base="$fwout/unpack/lib/firmware"
for f in adsp.mbn cdsp.mbn venus.mbn wlanmdsp.mbn a630_zap.mbn adspr.jsn adspua.jsn cdspr.jsn; do
    cp "$fw_base/qcom/sdm845/Xiaomi/beryllium/$f" "$fwout/initrd/lib/firmware/qcom/sdm845/Xiaomi/beryllium/"
done
cp "$fw_base/tas2559_uCDSP.bin" "$fwout/initrd/lib/firmware/"
cp "$fw_base/ath10k/WCN3990/hw1.0/board-2.bin" "$fwout/initrd/lib/firmware/ath10k/WCN3990/hw1.0/"

# Host linux-firmware files (BT + ath10k API + signed regulatory.db)
zstd -q -d -c /lib/firmware/qca/crbtfw21.tlv.zst > "$fwout/initrd/lib/firmware/qca/crbtfw21.tlv"
zstd -q -d -c /lib/firmware/qca/crnv21.bin.zst > "$fwout/initrd/lib/firmware/qca/crnv21.bin"
zstd -q -d -c /lib/firmware/ath10k/WCN3990/hw1.0/firmware-5.bin.zst > "$fwout/initrd/lib/firmware/ath10k/WCN3990/hw1.0/firmware-5.bin"
cp /lib/firmware/regulatory.db /lib/firmware/regulatory.db.p7s "$fwout/initrd/lib/firmware/"

(cd "$fwout/initrd" && find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 > "$fwout/fw-lab.cpio.gz")
echo "fw-lab.cpio.gz: $(du -h "$fwout/fw-lab.cpio.gz" | awk '{print $1}')"

# 4. Pack U-Boot FIT RAM image (< 64 MiB!)
python3 - "$out" "$fwout" <<'PY'
import gzip, hashlib, os, struct, subprocess, sys
from pathlib import Path

out, fwout = Path(sys.argv[1]), Path(sys.argv[2])
dtc = out / 'kernel/scripts/dtc/dtc'
mkimage = out / 'u-boot-build/tools/mkimage'
ubld = out / 'u-boot-build'
work = fwout / 'work'

dts_text = subprocess.check_output([str(dtc), '-I', 'dtb', '-O', 'dts', str(fwout / 'fw-lab.dtb')], text=True, stderr=subprocess.DEVNULL)
chosen = '\n/ {\n\tchosen {\n\t\tbootargs = "console=tty0 rdinit=/init panic=12 loglevel=5 uboot_handoff=1 fw_trial=1";\n\t};\n};\n'
(work / 'fw-uboot.dts').write_text(dts_text + chosen)
subprocess.run([str(dtc), '-I', 'dts', '-O', 'dtb', '-o', str(work / 'fw-uboot.dtb'), str(work / 'fw-uboot.dts')],
               check=True, stderr=subprocess.DEVNULL)
(work / 'Image.gz').write_bytes((out / 'kernel/arch/arm64/boot/Image.gz').read_bytes())
(work / 'fw-lab.cpio.gz').write_bytes((fwout / 'fw-lab.cpio.gz').read_bytes())
(work / 'payload.its').write_text('''/dts-v1/;
/ {
    description = "SpectreOS Lab Beryllium Firmware Trial FIT";
    #address-cells = <1>;
    images {
        kernel {
            description = "Pinned ARM64 Linux 7.4.0-rc4-beryllium-lab";
            data = /incbin/("Image.gz");
            type = "kernel"; arch = "arm64"; os = "linux";
            compression = "gzip"; load = <0xa0000000>; entry = <0xa0000000>;
            hash { algo = "sha256"; };
        };
        ramdisk {
            description = "RAM-only Firmware Trial initramfs";
            data = /incbin/("fw-lab.cpio.gz");
            type = "ramdisk"; arch = "arm64"; os = "linux";
            compression = "none"; load = <0xa8000000>;
            hash { algo = "sha256"; };
        };
        fdt {
            description = "Beryllium Tianma FW Trial DTB";
            data = /incbin/("fw-uboot.dtb");
            type = "flat_dt"; arch = "arm64";
            compression = "none"; load = <0xa7000000>;
            hash { algo = "sha256"; };
        };
    };
    configurations {
        default = "lab";
        lab {
            description = "SpectreOS Lab RAM-only FW trial";
            kernel = "kernel"; ramdisk = "ramdisk"; fdt = "fdt";
        };
    };
};
''')
env = dict(**os.environ)
env['PATH'] = f"{dtc.parent}:{env.get('PATH', '')}"
subprocess.run([str(mkimage), '-f', 'payload.its', 'fw-lab.itb'], cwd=work, env=env, check=True)

template = (out / 'boot.img').read_bytes()
uboot_kernel = gzip.compress((ubld / 'u-boot-nodtb.bin').read_bytes(), mtime=0) + (ubld / 'dts/dt.dtb').read_bytes()
fit_bytes = (work / 'fw-lab.itb').read_bytes()
def align(n): return (n + 4095) // 4096 * 4096
header = bytearray(template[:4096])
for off, val in ((8, len(uboot_kernel)), (16, len(fit_bytes)), (24, 0), (40, 0)):
    struct.pack_into('<I', header, off, val)
d = hashlib.sha1()
for b in (uboot_kernel, fit_bytes, b''):
    d.update(b); d.update(struct.pack('<I', len(b)))
header[576:608] = d.digest() + bytes(12)
img = bytes(header) + uboot_kernel + bytes(align(len(uboot_kernel)) - len(uboot_kernel)) + fit_bytes + bytes(align(len(fit_bytes)) - len(fit_bytes))
if len(img) >= 64 * 1024 * 1024:
    raise SystemExit(f"fw image too large: {len(img)} bytes")
dst = fwout / 'uboot-fw-boot.img'
dst.write_bytes(img)
print(f"PASS uboot-fw-boot.img ({len(img)} bytes, sha256={hashlib.sha256(img).hexdigest()})")
PY

# Clean up reproducible staging directories (~190 MB)
rm -rf "$fwout/unpack" "$fwout/work" "$fwout/initrd" "$fwout/fw-lab.cpio.gz"
