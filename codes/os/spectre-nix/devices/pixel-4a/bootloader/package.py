#!/usr/bin/env python3
"""Wrap and verify a Qualcomm SM7150 Pixel 4a (sunfish) U-Boot Android v0 boot image."""
from __future__ import annotations

import argparse
import gzip
import hashlib
import json
from pathlib import Path
import struct
import zlib

PAGE_SIZE = 4096
KERNEL_ADDR = 0x00008000
RAMDISK_ADDR = 0x01000000
SECOND_ADDR = 0x00F00000
TAGS_ADDR = 0x00000100
MAX_BOOT_BYTES = 16 * 1024 * 1024  # Sanity cap well under Pixel 4a's 64 MiB boot_a/boot_b


def align(n: int, page: int = PAGE_SIZE) -> int:
    return (n + page - 1) // page * page


def build_sunfish_uboot_image(uboot_nodtb: bytes, dtb: bytes) -> bytes:
    """Assemble a deterministic Android v0 boot.img matching sm7150-mainline/u-boot."""
    if len(uboot_nodtb) < 64 or uboot_nodtb[56:60] != b"ARM\x64":
        raise ValueError("u-boot-nodtb.bin lacks a valid ARM64 Image header (ARM\\x64)")
    if len(dtb) < 40 or dtb[:4] != b"\xd0\x0d\xfe\xed":
        raise ValueError("Device tree blob lacks valid FDT magic (0xd00dfeed)")
    if b"google,sunfish\0" not in dtb:
        raise ValueError("Device tree blob does not match Google Pixel 4a (google,sunfish)")

    kernel = gzip.compress(uboot_nodtb, compresslevel=9, mtime=0) + dtb
    header = bytearray(PAGE_SIZE)
    header[0:8] = b"ANDROID!"
    struct.pack_into(
        "<10I",
        header,
        8,
        len(kernel),   # kernel_size
        KERNEL_ADDR,   # kernel_addr
        0,             # ramdisk_size
        RAMDISK_ADDR,  # ramdisk_addr
        0,             # second_size
        SECOND_ADDR,   # second_addr
        TAGS_ADDR,     # tags_addr
        PAGE_SIZE,     # page_size
        0,             # header_version (v0)
        0,             # os_version
    )
    digest = hashlib.sha1()
    for blob in (kernel, b"", b""):
        digest.update(blob)
        digest.update(struct.pack("<I", len(blob)))
    header[576:608] = digest.digest() + bytes(12)

    pad = align(len(kernel), PAGE_SIZE) - len(kernel)
    image = bytes(header) + kernel + bytes(pad)
    if len(image) > MAX_BOOT_BYTES:
        raise ValueError(f"U-Boot image ({len(image)} bytes) exceeds {MAX_BOOT_BYTES}-byte safety limit")
    return image


def verify_sunfish_uboot_image(data: bytes) -> dict:
    """Strictly verify an assembled Pixel 4a U-Boot Android v0 boot image."""
    if len(data) < PAGE_SIZE * 2 or len(data) > MAX_BOOT_BYTES:
        raise ValueError(f"Unexpected U-Boot boot image size: {len(data)}")
    if data[:8] != b"ANDROID!":
        raise ValueError("Missing ANDROID! boot image magic")
    (
        kernel_size,
        kernel_addr,
        ramdisk_size,
        _ramdisk_addr,
        second_size,
        _second_addr,
        _tags_addr,
        page_size,
        header_version,
        _os_version,
    ) = struct.unpack_from("<10I", data, 8)
    if page_size != PAGE_SIZE or header_version != 0:
        raise ValueError(f"Unsupported Android boot header (v{header_version}, page {page_size})")
    if kernel_addr != KERNEL_ADDR:
        raise ValueError(f"Unexpected Sunfish U-Boot kernel_addr {hex(kernel_addr)} (expected {hex(KERNEL_ADDR)})")
    if kernel_size == 0 or ramdisk_size != 0 or second_size != 0:
        raise ValueError("Unexpected Sunfish U-Boot payload layout (expected kernel-only v0 image)")

    expected_len = PAGE_SIZE + align(kernel_size, PAGE_SIZE)
    if len(data) != expected_len:
        raise ValueError(f"Image size {len(data)} does not match aligned header+kernel size {expected_len}")

    kernel = data[PAGE_SIZE : PAGE_SIZE + kernel_size]
    digest = hashlib.sha1()
    for blob in (kernel, b"", b""):
        digest.update(blob)
        digest.update(struct.pack("<I", len(blob)))
    if data[576:596] != digest.digest():
        raise ValueError("Android boot image header SHA-1 ID mismatch")

    decoder = zlib.decompressobj(31)
    uboot = decoder.decompress(kernel) + decoder.flush()
    dtb = decoder.unused_data
    if not decoder.eof or len(uboot) < 64 or uboot[56:60] != b"ARM\x64":
        raise ValueError("Decompressed U-Boot payload lacks valid ARM64 header")
    if len(dtb) < 40 or dtb[:4] != b"\xd0\x0d\xfe\xed":
        raise ValueError("Appended DTB lacks valid FDT magic")
    if b"google,sunfish\0" not in dtb or b"qcom,sm7150\0" not in dtb:
        raise ValueError("Appended DTB is not for Google Pixel 4a (sm7150-google-sunfish)")

    return {
        "imageBytes": len(data),
        "kernelBytes": kernel_size,
        "ubootBytes": len(uboot),
        "dtbBytes": len(dtb),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    pack = sub.add_parser("pack", help="Assemble and verify u-boot-sm7150-google-sunfish.img")
    pack.add_argument("--uboot", type=Path, required=True, help="Path to u-boot-nodtb.bin")
    pack.add_argument("--dtb", type=Path, required=True, help="Path to sm7150-google-sunfish.dtb")
    pack.add_argument("--output", type=Path, required=True, help="Output Android boot image path")
    pack.add_argument("--metadata", type=Path, help="Optional JSON metadata output path")

    verify = sub.add_parser("verify", help="Verify an existing Pixel 4a U-Boot image")
    verify.add_argument("image", type=Path)

    args = parser.parse_args()
    if args.cmd == "pack":
        image = build_sunfish_uboot_image(args.uboot.read_bytes(), args.dtb.read_bytes())
        info = verify_sunfish_uboot_image(image)
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_bytes(image)
        if args.metadata:
            args.metadata.write_text(json.dumps(info, indent=2) + "\n")
        print(f"Verified Pixel 4a U-Boot image: {args.output} ({info['imageBytes']} bytes, sha256={info['sha256']})")
    elif args.cmd == "verify":
        info = verify_sunfish_uboot_image(args.image.read_bytes())
        print(json.dumps(info, indent=2))


if __name__ == "__main__":
    main()
