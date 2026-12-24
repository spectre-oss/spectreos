#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Pack Beryllium U-Boot + Linux Lab FIT into an Android boot v0 RAM image."""
import gzip
import hashlib
from pathlib import Path
import struct
import subprocess
import sys


def align(n: int, page: int = 4096) -> int:
    return (n + page - 1) // page * page


def wrap_boot(template: bytes, kernel: bytes, ramdisk: bytes) -> bytes:
    header = bytearray(template[:4096])
    for offset, value in ((8, len(kernel)), (16, len(ramdisk)), (24, 0), (40, 0)):
        struct.pack_into('<I', header, offset, value)
    digest = hashlib.sha1()
    for blob in (kernel, ramdisk, b''):
        digest.update(blob)
        digest.update(struct.pack('<I', len(blob)))
    header[576:608] = digest.digest() + bytes(12)
    image = bytes(header) + kernel + bytes(align(len(kernel)) - len(kernel))
    image += ramdisk + bytes(align(len(ramdisk)) - len(ramdisk))
    if len(image) >= 64 * 1024 * 1024:
        raise SystemExit('U-Boot + FIT exceeds 64 MiB Poco F1 boot limit')
    return image


FIT = '''/dts-v1/;
/ {
    description = "SpectreOS Lab Beryllium Linux FIT";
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
            description = "Static ARM64 Lab initramfs";
            data = /incbin/("lab.cpio.gz");
            type = "ramdisk"; arch = "arm64"; os = "linux";
            compression = "none"; load = <0xa8000000>;
            hash { algo = "sha256"; };
        };
        fdt {
            description = "Beryllium Tianma Lab DTB";
            data = /incbin/("lab-uboot.dtb");
            type = "flat_dt"; arch = "arm64";
            compression = "none"; load = <0xa7000000>;
            hash { algo = "sha256"; };
        };
    };
    configurations {
        default = "lab";
        lab {
            description = "SpectreOS Lab RAM-only U-Boot handoff";
            kernel = "kernel"; ramdisk = "ramdisk"; fdt = "fdt";
        };
    };
};
'''


def main():
    root = Path(__file__).resolve().parents[6]
    out = root / 'dist/os/spectre-lab/beryllium'
    ubld = out / 'u-boot-build'
    dtc = out / 'kernel/scripts/dtc/dtc'
    mkimage = ubld / 'tools/mkimage'

    template = (out / 'boot.img').read_bytes()
    uboot_bin = (ubld / 'u-boot-nodtb.bin').read_bytes()
    if uboot_bin[56:60] != b'ARM\x64':
        raise SystemExit('u-boot-nodtb.bin lacks ARM64 image header')
    uboot_dtb = (ubld / 'dts/dt.dtb').read_bytes()

    # Inject uboot_handoff=1 into /chosen/bootargs of the Linux Lab DTB via dtc round-trip
    work = out / 'fit-work'
    work.mkdir(exist_ok=True)
    dts_text = subprocess.check_output([str(dtc), '-I', 'dtb', '-O', 'dts', str(out / 'beryllium.dtb')], text=True)
    bootargs = 'console=tty0 rdinit=/init panic=12 loglevel=5 uboot_handoff=1'
    chosen_overlay = f'\n/ {{\n\tchosen {{\n\t\tbootargs = "{bootargs}";\n\t}};\n}};\n'
    (work / 'lab-uboot.dts').write_text(dts_text + chosen_overlay)
    subprocess.run([str(dtc), '-I', 'dts', '-O', 'dtb', '-o', str(work / 'lab-uboot.dtb'),
                    str(work / 'lab-uboot.dts')], check=True)

    (work / 'Image.gz').write_bytes((out / 'kernel/arch/arm64/boot/Image.gz').read_bytes())
    (work / 'lab.cpio.gz').write_bytes((out / 'lab.cpio.gz').read_bytes())
    (work / 'payload.its').write_text(FIT)

    env = dict(**subprocess.os.environ)
    env['PATH'] = f"{dtc.parent}:{env.get('PATH', '')}"
    subprocess.run([str(mkimage), '-f', 'payload.its', 'lab.itb'], cwd=work, env=env, check=True)

    fit_bytes = (work / 'lab.itb').read_bytes()
    uboot_kernel = gzip.compress(uboot_bin, mtime=0) + uboot_dtb
    img = wrap_boot(template, uboot_kernel, fit_bytes)
    dst = out / 'uboot-boot.img'
    dst.write_bytes(img)
    sha = hashlib.sha256(img).hexdigest()
    (out / 'uboot-boot.img.sha256').write_text(f"{sha}  uboot-boot.img\n")
    print(f"PASS Beryllium uboot-boot.img ({len(img)} bytes, sha256={sha})")


if __name__ == '__main__':
    main()
