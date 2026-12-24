#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build a RAM-only Sunfish U-Boot v2 diagnostic with an embedded DTB.

The ABL-facing DTB is an explicit input used only in the temporary Android
boot wrapper. A source-built DTB reproduces the saved stock DTB byte for
byte. This script never flashes or contacts the phone.
"""

import argparse
import gzip
import hashlib
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys


ABL_SHA256 = "461d4310c4e71a81c209060d8e8c17a5443a29a56c44506b5211d50e0c9bdd34"
RAM_DISABLED = (
    "EFI_RUNTIME_UPDATE_CAPSULE", "EFI_CAPSULE_ON_DISK", "EFI_CAPSULE_ON_DISK_EARLY",
    "EFI_CAPSULE_FIRMWARE_RAW", "EFI_VARIABLE_FILE_STORE", "EFI_MM_COMM_TEE",
    "USB_FUNCTION_FASTBOOT", "FASTBOOT", "FASTBOOT_FLASH", "CMD_FASTBOOT",
    "CMD_USB_MASS_STORAGE", "USB_FUNCTION_MASS_STORAGE", "USB_STORAGE", "MMC", "UFS", "SCSI", "QCOM_UFS",
    "CMD_SCSI", "CMD_UFS", "CMD_MMC", "BLKMAP", "CMD_BLKMAP", "CMD_DFU",
    "DFU", "DFU_MMC", "DFU_SCSI", "PANIC_HANG", "USE_PREBOOT", "UPDATE_TFTP",
)


def check_ram_config(config: list[str]) -> None:
    required = ("ENV_IS_NOWHERE", "EFI_VARIABLE_NO_STORE", "AUTOBOOT", "SYSRESET_CMD_RESET", "SYSRESET_PSCI")
    for symbol in required:
        if f"CONFIG_{symbol}=y" not in config:
            raise RuntimeError(f"RAM control requires CONFIG_{symbol}")
    for symbol in RAM_DISABLED:
        if f"CONFIG_{symbol}=y" in config:
            raise RuntimeError(f"RAM control unexpectedly enables CONFIG_{symbol}")


def run(*args: str, env: dict[str, str] | None = None) -> None:
    subprocess.run(args, check=True, env=env)


def diagnostic_dtb(data: bytes) -> bytes:
    """Keep the phone's storage controllers out of Linux platform probing."""
    import libfdt

    tree = libfdt.Fdt(data)
    if tree.getprop(0, "compatible").as_stringlist()[0] != "google,sunfish":
        raise ValueError("expected a Sunfish Linux DTB")
    tree.resize(len(data) + 128)
    for node, expected in (("ufshc@1d84000", "qcom,sm7150-ufshc"),
                           ("mmc@7c4000", "qcom,sm7150-sdhci"),
                           ("mmc@8804000", "qcom,sm7150-sdhci")):
        offset = tree.path_offset("/soc@0/" + node)
        if expected not in tree.getprop(offset, "compatible").as_stringlist():
            raise ValueError(f"unexpected storage controller at {node}")
        tree.setprop_str(offset, "status", "disabled")
    tree.pack()
    return bytes(tree.as_bytearray())


def check_bootloader_return(config: list[str], dtb: bytes) -> None:
    for symbol in ("REBOOT_MODE", "POWER_RESET_QCOM_PON", "SPMI_MSM_PMIC_ARB",
                   "MFD_SPMI_PMIC"):
        if f"CONFIG_{symbol}=y" not in config:
            raise ValueError(f"bootloader return requires CONFIG_{symbol}")
    import libfdt

    tree = libfdt.Fdt(dtb)
    pon = tree.path_offset("/soc@0/spmi@c440000/pmic@0/pon@800")
    if ("qcom,pm8998-pon" not in tree.getprop(pon, "compatible").as_stringlist()
            or tree.getprop(pon, "mode-bootloader").as_uint32() != 2):
        raise ValueError("unexpected Sunfish PON bootloader mode")


def write_changed(path: Path, data: bytes) -> None:
    """Keep Kbuild dependencies current without forcing another link."""
    if not path.is_file() or path.read_bytes() != data:
        path.write_bytes(data)


def display_payload(root: Path, busybox: Path, *, return_bootloader: bool = False,
                    module_manifest: str | None = None, trace_results: bool = False,
                    lab: bytes | None = None) -> dict[str, bytes]:
    raw = (root / "SHA256SUMS").read_bytes()
    if module_manifest is not None and hashlib.sha256(raw).hexdigest() != module_manifest:
        raise ValueError("kernel manifest digest mismatch")
    manifest = {}
    for line in raw.decode().splitlines():
        digest, name = line.split(maxsplit=1)
        if name in manifest:
            raise ValueError(f"duplicate staged file {name}")
        manifest[name] = digest

    def checked(name: str) -> bytes:
        data = (root / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != manifest.get(name):
            raise ValueError(f"staged hash mismatch for {name}")
        return data

    config = checked("config").decode().splitlines()
    for symbol in ("EFI_ZBOOT", "EFI_STUB", "BLK_DEV_INITRD", "RD_GZIP",
                   "DRM_PANEL_SAMSUNG_AMS581VF01", "TOUCHSCREEN_STMFTS",
                   "USB_CONFIGFS_ACM", "DEVTMPFS", "MAGIC_SYSRQ"):
        if f"CONFIG_{symbol}=y" not in config:
            raise ValueError(f"display kernel requires CONFIG_{symbol}")
    kernel = checked("vmlinuz")
    dtb = checked("sm7150-google-sunfish.dtb")
    if not kernel.startswith(b"MZ") or not dtb.startswith(b"\xd0\x0d\xfe\xed"):
        raise ValueError("invalid EFI kernel or Linux DTB")
    if return_bootloader:
        check_bootloader_return(config, dtb)
    if lab is not None:
        return {"sunfish-vmlinuz": kernel, "sunfish-linux.dtb": diagnostic_dtb(dtb),
                "sunfish-initrd.gz": lab}
    probe = runpy.run_path(str(Path(__file__).parent / "nfc/build-ram-probe.py"))
    module = None
    if module_manifest is not None:
        for flag in ("MODULES=y", "USB_ACM=m", "SYSFS=y"):
            if "CONFIG_" + flag not in config:
                raise ValueError(f"module check requires CONFIG_{flag}")
        matches = [name for name in manifest if re.fullmatch(
            r"lib/modules/[0-9][\w.+-]*/kernel/drivers/usb/class/cdc-acm\.ko\.zst", name, re.ASCII)]
        if len(matches) != 1:
            raise ValueError("expected exactly one staged cdc-acm module")
        name = matches[0]
        module = (name.split("/")[2], manifest["vmlinuz"], checked(name))
    if trace_results:
        for flag in ("FW_LOADER", "TRACING", "EVENT_TRACING"):
            if f"CONFIG_{flag}=y" not in config:
                raise ValueError(f"request tracing requires CONFIG_{flag}")
    initrd = probe["make_initrd"](busybox, {}, True, return_bootloader=return_bootloader,
                                 cdc_acm=module, trace_results=trace_results)
    return {"sunfish-vmlinuz": kernel, "sunfish-linux.dtb": diagnostic_dtb(dtb),
            "sunfish-initrd.gz": initrd}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--uboot-tree", type=Path, required=True)
    parser.add_argument("--build-dir", type=Path, required=True)
    parser.add_argument("--dtc", type=Path, required=True)
    parser.add_argument("--abl-dtb", "--stock-dtb", dest="abl_dtb", type=Path,
                        required=True, help="ABL-facing DTB, preferably source-built")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--auto-usb-console", action="store_true",
                        help="start the U-Boot ACM console in preboot for a bounded diagnostic")
    parser.add_argument("--usb-heartbeat-seconds", type=int,
                        help="start USB ACM, then wait and reset after the host connects")
    parser.add_argument("--screen-heartbeat-seconds", type=int,
                        help="print a screen marker, wait this many seconds, then reset")
    parser.add_argument("--usb-enumeration-seconds", type=int,
                        help="pump USB ACM without a blocking console, then reset")
    parser.add_argument("--no-storage", action="store_true",
                        help="use a volatile build without storage drivers")
    parser.add_argument("--display-kernel-out", type=Path,
                        help="embed Linux and a storage-disabled DTB copy (requires pylibfdt)")
    parser.add_argument("--display-busybox", type=Path,
                        help="static AArch64 BusyBox for the display initramfs")
    parser.add_argument("--lab-initrd", type=Path,
                        help="use a locally built SpectreOS Lab RAM archive with its pinned digest")
    parser.add_argument("--lab-sha256")
    parser.add_argument("--check-cdc-acm", metavar="MANIFEST_SHA256",
                        help="include the cdc-acm load check pinned to this SHA256SUMS digest")
    parser.add_argument("--trace-results", action="store_true",
                        help="report bounded firmware request categories and remote processor states")
    parser.add_argument("--return-bootloader", action="store_true",
                        help="request Fastboot after the Linux display report timer expires")
    parser.add_argument("--direct-lab", action="store_true",
                        help="Start Lab without U-Boot USB enumeration")
    parser.add_argument("--display-markers", action="store_true",
                        help="signal entry and unexpected return over bounded USB ACM")
    parser.add_argument("--ramdisk-kernel", action="store_true",
                        help="use the Android RAM payload for the pinned EFI kernel")
    parser.add_argument("--jobs", type=int, default=8)
    args = parser.parse_args()
    tree = args.uboot_tree.resolve()
    build = args.build_dir.resolve()
    dtc = args.dtc.resolve()
    abl_dtb = args.abl_dtb.resolve()
    output = args.output.resolve()
    if args.jobs < 1:
        parser.error("jobs must be positive")
    modes = sum((args.auto_usb_console, args.usb_heartbeat_seconds is not None,
                 args.screen_heartbeat_seconds is not None,
                 args.usb_enumeration_seconds is not None, args.display_kernel_out is not None))
    if modes > 1:
        parser.error("select only one diagnostic mode")
    lab = None
    if args.lab_initrd is not None or args.lab_sha256 is not None:
        if not (args.lab_initrd and args.lab_sha256 and args.return_bootloader
                and args.ramdisk_kernel and not args.trace_results and args.check_cdc_acm is None):
            parser.error("Lab requires a pinned initrd, RAM kernel and bootloader return without extra probes")
        lab = args.lab_initrd.read_bytes()
        if not lab.startswith(b"\x1f\x8b") or hashlib.sha256(lab).hexdigest() != args.lab_sha256:
            parser.error("Lab archive format or digest mismatch")
    if args.direct_lab and lab is None:
        parser.error("--direct-lab requires a verified Lab archive")
    if bool(args.display_kernel_out) != bool(args.display_busybox):
        parser.error("supply both --display-kernel-out and --display-busybox")
    if args.display_kernel_out and not args.no_storage:
        parser.error("the display diagnostic requires --no-storage")
    if args.return_bootloader and not args.display_kernel_out:
        parser.error("--return-bootloader requires the display diagnostic")
    if args.display_markers and not args.display_kernel_out:
        parser.error("--display-markers requires the display diagnostic")
    if args.ramdisk_kernel and not args.display_markers:
        parser.error("--ramdisk-kernel requires --display-markers")
    if args.check_cdc_acm is not None and not (args.ramdisk_kernel and args.return_bootloader):
        parser.error("--check-cdc-acm requires --ramdisk-kernel and --return-bootloader")
    if args.trace_results and not (args.ramdisk_kernel and args.return_bootloader):
        parser.error("--trace-results requires --ramdisk-kernel and --return-bootloader")
    if args.no_storage and not (args.usb_enumeration_seconds or args.display_kernel_out):
        parser.error("--no-storage requires a bounded USB or display diagnostic")
    for seconds in (args.usb_heartbeat_seconds, args.screen_heartbeat_seconds,
                    args.usb_enumeration_seconds):
        if seconds is not None and not 5 <= seconds <= 60:
            parser.error("heartbeat must last 5 to 60 seconds")
    if not (tree / "Makefile").is_file() or not dtc.is_file() or not abl_dtb.is_file():
        parser.error("U-Boot source, dtc, and ABL-facing DTB must exist")
    if abl_dtb.read_bytes()[:4] != b"\xd0\x0d\xfe\xed":
        parser.error("ABL-facing DTB lacks FDT magic")
    if args.no_storage and hashlib.sha256(abl_dtb.read_bytes()).hexdigest() != ABL_SHA256:
        parser.error("expected the pinned source-built ABL-facing DTB")
    if dtc.name != "dtc":
        parser.error("dtc executable must be named dtc")
    for tool in ("make", "aarch64-linux-gnu-gcc", "gzip", "mkbootimg", "avbtool"):
        if not shutil.which(tool):
            parser.error(f"missing {tool}")
    build.mkdir(parents=True, exist_ok=True)
    env = os.environ.copy()
    env["PATH"] = str(dtc.parent) + os.pathsep + env["PATH"]
    env["SOURCE_DATE_EPOCH"] = "0"
    env["KBUILD_BUILD_USER"] = "spectreos"
    env["KBUILD_BUILD_HOST"] = "sunfish"
    make = ["make", "-C", str(tree), f"O={build}",
            "CROSS_COMPILE=aarch64-linux-gnu-"]
    fragments = ["qcom_defconfig", "qcom-phone.config"]
    if not args.no_storage:
        fragments.append("tauchgang.config")
    run(*make, *fragments, env=env)
    run(str(tree / "scripts/config"), "--file", str(build / ".config"),
        "--disable", "TOOLS_LIBCRYPTO", "--disable", "TOOLS_KWBIMAGE",
        "--disable", "TOOLS_MKEFICAPSULE", "--enable", "OF_EMBED",
        "--disable", "OF_SEPARATE", env=env)
    if args.usb_enumeration_seconds is not None or args.display_markers:
        run(str(tree / "scripts/config"), "--file", str(build / ".config"),
            "--enable", "CMD_USB_ACM_HEARTBEAT",
            "--set-val", "USB_GADGET_VENDOR_NUM", "0x18d1",
            "--set-val", "USB_GADGET_PRODUCT_NUM", "0x4ee7", env=env)
    if args.no_storage:
        inputs = {}
        flags = [opt for symbol in RAM_DISABLED for opt in ("--disable", symbol)]
        if args.display_kernel_out:
            inputs = display_payload(args.display_kernel_out, args.display_busybox,
                                     return_bootloader=args.return_bootloader,
                                     module_manifest=args.check_cdc_acm,
                                     trace_results=args.trace_results, lab=lab)
            for name, data in inputs.items():
                write_changed(build / name, data)
            flags.extend(["--enable", "CMD_SUNFISH_RAM"])
            if args.ramdisk_kernel:
                flags.extend(["--enable", "SUNFISH_RAMDISK_KERNEL"])
                if args.trace_results:
                    flags.extend(["--enable", "SUNFISH_FIRMWARE_TRACE"])
                kernel = inputs.pop("sunfish-vmlinuz")
                meta = len(kernel).to_bytes(4, "big") + hashlib.sha256(kernel).digest()
                inputs["sunfish-kernel-meta"] = meta
                write_changed(build / "sunfish-kernel-meta", meta)
            command = "sunfish_ram"
            if args.direct_lab:
                command = "echo LAB_VERIFY_KERNEL; sunfish_ram; echo LAB_BOOT_RETURNED"
            elif args.display_markers:
                command = "usb_acm_heartbeat 5 before; sunfish_ram; usb_acm_heartbeat 5 returned"
        else:
            command = f"usb_acm_heartbeat {args.usb_enumeration_seconds}"
        diagnostic_env = build / "qcom-phone-usbacm.env"
        environment = ("bootdelay=-2\nstdin=serial\nstdout=serial,vidconsole\nstderr=serial,vidconsole\n"
                       f"preboot=\nbootcmd={command}; reset\n")
        write_changed(diagnostic_env, environment.encode())
        run(str(tree / "scripts/config"), "--file", str(build / ".config"),
            *flags, "--enable", "EFI_VARIABLE_NO_STORE", "--enable", "USB_GADGET_DOWNLOAD",
            "--set-str", "ENV_DEFAULT_ENV_TEXT_FILE", str(diagnostic_env), env=env)
    elif modes:
        phone_env = (tree / "board/qualcomm/qcom-phone.env").read_text()
        if phone_env.count("\npreboot=") != 1:
            raise RuntimeError("expected exactly one phone preboot definition")
        diagnostic_env = build / "qcom-phone-usbacm.env"
        if args.auto_usb_console or args.usb_heartbeat_seconds is not None:
            phone_env = phone_env.replace("\npreboot=", "\npreboot=run serial_gadget; ")
        if (args.usb_heartbeat_seconds is not None or
            args.screen_heartbeat_seconds is not None or
            args.usb_enumeration_seconds is not None):
            preboot = next((line for line in phone_env.splitlines()
                            if line.startswith("preboot=")), None)
            if preboot is None:
                raise RuntimeError("diagnostic preboot was not generated")
            phone_env = phone_env.replace(preboot,
                "preboot=run serial_gadget" if args.usb_heartbeat_seconds is not None else "preboot=")
            old_bootcmd = "bootcmd=bootefi bootmgr; pause; run menucmd"
            if phone_env.count(old_bootcmd) != 1:
                raise RuntimeError("expected exactly one phone bootcmd")
            seconds = (args.usb_heartbeat_seconds or args.screen_heartbeat_seconds
                       or args.usb_enumeration_seconds)
            marker = ("SUNFISH_USB_HEARTBEAT" if args.usb_heartbeat_seconds is not None
                      else "SUNFISH_SCREEN_HEARTBEAT")
            bootcmd = (f"bootcmd=usb_acm_heartbeat {seconds}; reset"
                       if args.usb_enumeration_seconds is not None else
                       f"bootcmd=echo {marker}; sleep {seconds}; reset")
            phone_env = phone_env.replace(old_bootcmd, bootcmd)
        diagnostic_env.write_text(phone_env)
        run(str(tree / "scripts/config"), "--file", str(build / ".config"),
            "--set-str", "ENV_DEFAULT_ENV_TEXT_FILE", str(diagnostic_env), env=env)
    run(*make, "olddefconfig", env=env)
    config = (build / ".config").read_text().splitlines()
    if args.no_storage:
        check_ram_config(config)
        if ("CONFIG_SUNFISH_FIRMWARE_TRACE=y" in config) != args.trace_results:
            raise RuntimeError("unexpected firmware trace selection")
        if ("CONFIG_SUNFISH_RAMDISK_KERNEL=y" in config) != args.ramdisk_kernel:
            raise RuntimeError("unexpected RAM kernel source")
        if ("CONFIG_CMD_SUNFISH_RAM=y" in config) != bool(args.display_kernel_out):
            raise RuntimeError("unexpected embedded Linux selection")
    if "CONFIG_OF_EMBED=y" not in config or "CONFIG_OF_BOARD=y" not in config:
        raise RuntimeError("embedded and board FDT support were not both enabled")
    if (args.usb_enumeration_seconds is not None or args.display_markers) and (
        "CONFIG_CMD_USB_ACM_HEARTBEAT=y" not in config or
        "CONFIG_USB_GADGET_VENDOR_NUM=0x18d1" not in config or
        "CONFIG_USB_GADGET_PRODUCT_NUM=0x4ee7" not in config
    ):
        raise RuntimeError("bounded USB enumeration configuration is missing")
    if modes and not any(
        line.startswith('CONFIG_ENV_DEFAULT_ENV_TEXT_FILE="')
        and "qcom-phone-usbacm.env" in line for line in config):
        raise RuntimeError("diagnostic USB environment was not selected")
    run(*make, "-j" + str(args.jobs),
        "CONFIG_DEFAULT_DEVICE_TREE=qcom/sm7150-google-sunfish", env=env)
    raw = (build / "u-boot.bin").read_bytes()
    dtb = (build / "dts/dt.dtb").read_bytes()
    if raw[56:60] != b"ARM\x64" or dtb[:4] != b"\xd0\x0d\xfe\xed":
        raise RuntimeError("built U-Boot or its embedded DTB has an invalid header")
    if raw.count(dtb) != 1:
        raise RuntimeError("Sunfish DTB is not embedded exactly once in U-Boot")
    if args.no_storage and (b"bootdelay=-2\x00" not in raw or b"preboot=scsi" in raw):
        raise RuntimeError("unexpected RAM boot environment")
    if args.no_storage:
        if f"bootcmd={command}; reset\0".encode() not in raw:
            raise RuntimeError("RAM diagnostic reset fallback absent")
        for name, data in inputs.items():
            if raw.count(data) != 1:
                raise RuntimeError(f"invalid embedded payload {name}")
        if args.ramdisk_kernel and (kernel in raw or len(raw) + 0x80000 + 0x180000 >= 0x1000000):
            raise RuntimeError("expanded U-Boot must leave the kernel RAM area free")
        if len(raw) + 0x8000 >= 0x01f00000:
            raise RuntimeError("expanded U-Boot overlaps the advertised ABL DTB offset")
    if modes:
        expected_preboot = (b"preboot=run serial_gadget; scsi scan;" if args.auto_usb_console
            else b"preboot=run serial_gadget\x00" if args.usb_heartbeat_seconds is not None
            else b"preboot=\x00")
        if expected_preboot not in raw:
            raise RuntimeError("built U-Boot lacks selected diagnostic preboot")
    if (args.usb_heartbeat_seconds is not None or
        args.screen_heartbeat_seconds is not None or
        args.usb_enumeration_seconds is not None):
        seconds = (args.usb_heartbeat_seconds or args.screen_heartbeat_seconds
                   or args.usb_enumeration_seconds)
        marker = ("SUNFISH_USB_HEARTBEAT" if args.usb_heartbeat_seconds is not None
                  else "SUNFISH_SCREEN_HEARTBEAT")
        expected_bootcmd = (f"bootcmd=usb_acm_heartbeat {seconds}; reset"
            if args.usb_enumeration_seconds is not None else
            f"bootcmd=echo {marker}; sleep {seconds}; reset")
        if expected_bootcmd.encode() not in raw:
            raise RuntimeError("built U-Boot lacks selected heartbeat command")
        if args.usb_enumeration_seconds is not None and b"SUNFISH_USB_ACM_HEARTBEAT_BEGIN" not in raw:
            raise RuntimeError("built U-Boot lacks USB heartbeat implementation")
    payload = build / "sunfish-embedded-kernel-payload"
    payload.write_bytes(gzip.compress(raw, compresslevel=9, mtime=0) + dtb)
    output.parent.mkdir(parents=True, exist_ok=True)
    run(sys.executable, str(Path(__file__).with_name("build-uboot-v2-control.py")),
        "--kernel", str(payload), "--dtb", str(abl_dtb),
        "--output", str(output),
        *(["--ramdisk-kernel", str(build / "sunfish-vmlinuz")] if args.ramdisk_kernel else []),
        env=env)


if __name__ == "__main__":
    main()
