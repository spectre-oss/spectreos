#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Repack a known working Pixel 4a RAM-boot image for the KGSL probe."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


PARTITION_SIZE = 67108864
KERNEL_OFFSET = 0x8000
RAMDISK_OFFSET = 0x1000000


def build(baseline, kernel, output, hfi_audit=False, vote_audit=False,
          tcs_audit=False, sqe_probe=False, tcs_dcvs_audit=False,
          bus_path_audit=False, dcvs_dtcm_probe=False, oob_nvic_probe=False,
          dcvs_mailbox_probe=False, mainline_probe=False):
    if output.name != "boot.img":
        raise ValueError("AVB verification requires an output named boot.img")
    if kernel.stat().st_size >= RAMDISK_OFFSET - KERNEL_OFFSET:
        raise ValueError("compressed kernel overlaps the advertised ramdisk offset")
    with TemporaryDirectory() as work:
        args = subprocess.check_output([
            "unpack_bootimg", "--boot_img", baseline, "--out", work,
            "--format", "mkbootimg", "-0",
        ]).decode().split("\0")
        if args[-1] == "":
            args.pop()
        old_kernel = args.index("--kernel") + 1
        old_command = args.index("--cmdline") + 1
        command = args[old_command]
        prior = "msm_adreno.sunfish_gmu_hfi_probe=1"
        if command.count(prior) != 1 or "msm_adreno.sunfish_gmu_heartbeat=1" not in command:
            raise ValueError("baseline boot image is not the expected GMU probe")
        args[old_kernel] = str(kernel.resolve())
        args[old_command] = command.replace(
            prior, "msm_adreno.sunfish_gmu_kgsl_probe=1")
        if hfi_audit:
            args[old_command] += " msm_kgsl_core.sunfish_hfi_audit=1"
        if vote_audit:
            args[old_command] += " msm_kgsl_core.sunfish_hfi_vote_audit=1"
        if tcs_audit:
            args[old_command] += " msm_kgsl_core.sunfish_tcs_audit=1"
        if sqe_probe:
            args[old_command] += " msm_adreno.sunfish_sqe_probe=1 panic=10"
        if tcs_dcvs_audit:
            args[old_command] += " msm_kgsl_core.sunfish_tcs_dcvs_audit=1"
        if bus_path_audit:
            args[old_command] += " msm_kgsl_core.sunfish_bus_audit=1"
        if dcvs_dtcm_probe:
            args[old_command] += " msm_adreno.sunfish_dcvs_dtcm_probe=1"
        if oob_nvic_probe:
            args[old_command] += " msm_adreno.sunfish_oob_nvic_probe=1"
        if dcvs_mailbox_probe:
            args[old_command] += " msm_adreno.sunfish_dcvs_mailbox_probe=1"
        if mainline_probe:
            args[old_command] += " msm_adreno.sunfish_gmu_mainline_probe=1"
        subprocess.run(["mkbootimg", *args, "-o", output], check=True)
    subprocess.run([
        "avbtool", "add_hash_footer", "--image", output,
        "--partition_name", "boot", "--partition_size", str(PARTITION_SIZE),
        "--algorithm", "NONE",
    ], check=True)
    subprocess.run(["avbtool", "verify_image", "--image", output], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("kernel_lz4", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--hfi-audit", action="store_true",
                        help="trace only early HFI command IDs and sizes")
    parser.add_argument("--vote-audit", action="store_true",
                        help="trace the first GPU performance and bandwidth tables")
    parser.add_argument("--tcs-audit", action="store_true",
                        help="read bounded GMU RSC TCS registers during startup")
    parser.add_argument("--sqe-probe", action="store_true",
                        help="run a bounded SQE register probe with reboot watchdog")
    parser.add_argument("--tcs-dcvs-audit", action="store_true",
                        help="read RSC bank 3 around the first 24 DCVS requests")
    parser.add_argument("--bus-path-audit", action="store_true",
                        help="log the first 32 GPU bus-client requests")
    parser.add_argument("--dcvs-dtcm-probe", action="store_true",
                        help="test Cortex-M3 visibility of four DCVS DTCM words")
    parser.add_argument("--oob-nvic-probe", action="store_true",
                        help="sample Cortex-M3 pending IRQs around one DCVS OOB request")
    parser.add_argument("--dcvs-mailbox-probe", action="store_true",
                        help="exchange two bounded DCVS mailbox requests in GMU DTCM")
    parser.add_argument("--mainline-probe", action="store_true",
                        help="run independent three-queue HFI startup diagnostic")
    options = parser.parse_args()
    build(options.baseline, options.kernel_lz4, options.output,
          options.hfi_audit, options.vote_audit, options.tcs_audit,
          options.sqe_probe, options.tcs_dcvs_audit, options.bus_path_audit,
          options.dcvs_dtcm_probe, options.oob_nvic_probe,
          options.dcvs_mailbox_probe, options.mainline_probe)
