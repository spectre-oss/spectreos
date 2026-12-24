#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build a RAM-only Sunfish NFC or display probe from a staged kernel."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile


MOUNTS = r'''#!/bin/sh
export PATH=/bin:/sbin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
mount -t configfs configfs /sys/kernel/config
'''

TIMER = r'''
(
  sleep 35
  reboot -f
  sleep 5
  echo b > /proc/sysrq-trigger
) &
timer=$!
'''

USB_BIND = r'''
for attempt in 1 2 3 4 5 6 7 8 9 10; do
  for udc in /sys/class/udc/*; do
    [ -e "$udc" ] || continue
    if echo "${udc##*/}" > "$g/UDC"; then break 2; fi
  done
  sleep 1
done
'''

USB = r'''
g=/sys/kernel/config/usb_gadget/nfcprobe
mkdir -p "$g/strings/0x409" "$g/configs/c.1/strings/0x409" "$g/functions/acm.usb0"
echo 0x18d1 > "$g/idVendor"
echo 0x4ee7 > "$g/idProduct"
echo nfcprobe > "$g/strings/0x409/serialnumber"
echo SpectreOS > "$g/strings/0x409/manufacturer"
echo 'Sunfish NFC probe' > "$g/strings/0x409/product"
echo serial > "$g/configs/c.1/strings/0x409/configuration"
ln -s "$g/functions/acm.usb0" "$g/configs/c.1/acm.usb0"
''' + USB_BIND

# trace_raw_output_prep() normally prints only the event name. Restrict
# matches to the three firmware TP_printk formats and omit task prefixes.
FIRMWARE_REPORT = r'''
echo 'FIRMWARE_REQUEST_TRACE_BEGIN'
for event in result filesystem source; do
  enabled=$(cat "$tracing/events/firmware_request/$event/enable" 2>/dev/null) || enabled=unavailable
  echo "trace_$event=$enabled"
done
if [ -r "$tracing/trace" ]; then
  active=$(cat "$tracing/tracing_on" 2>/dev/null) || active=unavailable
  echo "tracing_on=$active"
  pattern='(result: name=[^[:space:]]* status=-?[0-9]+|filesystem: name=[^[:space:]]+ path=[^[:space:]]+|source: name=[^[:space:]]+ kind=(built-in|shared))$'
  grep -E "(^|[[:space:]])(firmware_request:)?$pattern" "$tracing/trace" > "${TMPDIR:-/tmp}/firmware-events"
  case $? in
    0) grep -Eo "$pattern" "${TMPDIR:-/tmp}/firmware-events" | tail -n 80 ;;
    1) echo 'firmware_events=no_matching_lines' ;;
    *) echo 'firmware_events=read_error' ;;
  esac
else
  echo 'firmware_events=unavailable'
fi
echo 'FIRMWARE_REQUEST_TRACE_END'
'''

INIT = MOUNTS + TIMER.replace("sleep 35", "sleep 30") + r'''
mount -t tracefs tracefs /sys/kernel/tracing 2>/dev/null || true
''' + USB + r'''{
  echo 'NFC_PROBE_BEGIN'
  uname -r
  for module in nfc nci st-nci st-nci_i2c; do
    insmod "/modules/$module.ko"
    echo "insmod $module rc=$?"
  done
  sleep 5
  for dev in /sys/bus/i2c/devices/*-0008; do
    [ -e "$dev" ] && echo "i2c_device=${dev##*/}"
    [ -L "$dev/driver" ] && echo "driver=$(readlink "$dev/driver")"
  done
  for dev in /sys/class/nfc/nfc*; do [ -e "$dev" ] && echo "nfc_adapter=${dev##*/}"; done
  dmesg | grep -Ei 'st.nci|st21|nfc|i2c.*0008' | tail -n 40
  tracing=/sys/kernel/tracing
''' + FIRMWARE_REPORT + r'''
  echo 'NFC_PROBE_END'
} > /tmp/nfc-report 2>&1
cat /tmp/nfc-report > /dev/kmsg
if [ -c /dev/ttyGS0 ]; then cat /tmp/nfc-report > /dev/ttyGS0 & fi
wait "$timer"
'''


DISPLAY_REPORT = r'''
echo SUNFISH_DISPLAY_BEGIN
uname -r
dt="$sys/firmware/devicetree/base"
if [ -r "$dt/compatible" ]; then
  tr '\000' '\n' < "$dt/compatible"
fi
for node in ufshc@1d84000 mmc@7c4000 mmc@8804000; do
  status="$dt/soc@0/$node/status"
  if [ -r "$status" ]; then
    echo "$node=$(tr -d '\000' < "$status")"
  else
    echo "$node=status_unavailable"
  fi
done
for d in "$sys"/bus/mipi-dsi/devices/* "$sys"/bus/i2c/devices/*-0049; do
  [ -d "$d" ] || continue
  echo "device=${d##*/}"
  if [ -r "$d/of_node/compatible" ]; then
    tr '\000' '\n' < "$d/of_node/compatible"
  fi
  driver=$(readlink "$d/driver")
  echo "driver=${driver##*/}"
  if [ -r "$d/power/wakeup" ]; then echo "wakeup=$(cat "$d/power/wakeup")"; fi
done
for d in "$sys"/class/drm/card*-DSI-* "$sys"/class/backlight/*; do
  [ -d "$d" ] || continue
  echo "device=${d##*/}"
  for key in status enabled modes brightness actual_brightness max_brightness bl_power; do
    if [ -r "$d/$key" ]; then echo "$key=$(cat "$d/$key")"; fi
  done
done
for state in "$sys"/kernel/debug/dri/*/state; do
  [ -r "$state" ] && grep -E '^[[:space:]]*(crtc\[|active=|mode:)' "$state" | tail -n 12
done
if dmesg >/dev/null; then
  echo "dcs_failures=$(dmesg | grep -c 'DCS on failed')"
  echo "prepare_failures=$(dmesg | grep -c 'prepare failed, leaving rails')"
else
  echo 'panel_log=unavailable'
fi
echo SUNFISH_DISPLAY_END
'''

# Run the reset timer independently of the USB and display drivers. This
# cannot recover a hang before init starts or a kernel that stops scheduling.
DISPLAY_SETUP = MOUNTS + TIMER + r'''
mount -t debugfs debugfs /sys/kernel/debug
''' + USB.replace("nfcprobe", "displayprobe").replace("NFC probe", "display probe")
DISPLAY_INIT = DISPLAY_SETUP + r'''
sleep 5
sys=/sys
{
''' + DISPLAY_REPORT + r'''
} > /tmp/display-report 2>/dev/null
cat /tmp/display-report > /dev/kmsg
if [ -c /dev/ttyGS0 ]; then cat /tmp/display-report > /dev/ttyGS0 & fi
wait "$timer"
'''


def cdc_acm_check(work: Path, release: str, kernel_hash: str, packed: bytes) -> str:
    """Stage only the matching USB class driver. Leave the gadget built in."""
    if not re.fullmatch(r"[0-9][\w.+-]*", release, re.ASCII) or not re.fullmatch(
            r"[0-9a-f]{64}", kernel_hash):
        raise ValueError("invalid module check identity")
    busybox = (work / "bin/busybox").read_bytes()
    if any(name not in busybox for name in (b"insmod\0", b"sha256sum\0")):
        raise ValueError("module check requires BusyBox insmod and sha256sum")
    path = work / "modules/cdc-acm.ko"
    data = subprocess.check_output(["zstd", "-dc"], input=packed)
    if data[:6] != b"\x7fELF\x02\x01" or data[16:20] != b"\x01\x00\xb7\x00":
        raise ValueError("expected an AArch64 kernel module")
    path.write_bytes(data)

    def field(name: str) -> str:
        return subprocess.check_output(["modinfo", "-F", name, path], text=True).strip()

    if (field("name") != "cdc_acm" or field("depends") or
            field("vermagic").partition(" ")[0] != release):
        raise ValueError("unexpected module name, dependencies or kernel release")
    digest = hashlib.sha256(data).hexdigest()
    return f'''
echo module_name=cdc_acm
echo staged_vmlinuz_sha256={kernel_hash}
echo staged_module_zst_sha256={hashlib.sha256(packed).hexdigest()}
echo expected_module_sha256={digest}
echo expected_release={release}
actual=$(busybox sha256sum /modules/cdc-acm.ko)
actual=${{actual%% *}}
echo "module_sha256=$actual"
if [ "$(uname -r)" != "{release}" ]; then
  echo module_result=release_mismatch
elif [ "$actual" != "{digest}" ]; then
  echo module_result=hash_mismatch
elif [ -d /sys/module/cdc_acm ]; then
  echo module_result=already_present
else
  busybox insmod /modules/cdc-acm.ko >/dev/null 2>&1
  rc=$?
  echo "module_insmod_rc=$rc"
  if [ "$rc" != 0 ]; then
    echo module_result=load_failed
  elif [ "$(cat /sys/module/cdc_acm/initstate)" = live ] &&
       [ -L /sys/module/cdc_acm/drivers/usb:cdc_acm ]; then
    echo module_result=live_registered
  else
    echo module_result=registration_unconfirmed
  fi
fi
'''


def build_trace_summary(target: Path, compiler: str = "aarch64-linux-gnu-gcc") -> None:
    firmware = Path(__file__).resolve().parents[1]
    inventory = json.loads((firmware / "staged-inventory.json").read_text())
    entries = []
    for category, names in inventory.items():
        if not re.fullmatch(r"[a-z_]{1,48}", category):
            raise ValueError("invalid firmware category")
        for name in names:
            if not re.fullmatch(r"[a-zA-Z0-9_./-]+", name):
                raise ValueError("invalid inventory name")
            entries.append(f'{{"{name}", "{category}"}},\n')
    with tempfile.TemporaryDirectory() as include:
        (Path(include) / "trace-inventory.h").write_text("".join(entries))
        subprocess.run([compiler, "-static", "-O2", "-Wall", "-Wextra", "-Werror",
                        "-s", "-I", include, str(firmware / "trace-summary.c"),
                        "-o", str(target)], check=True)


def make_initrd(busybox: Path, paths: dict[str, Path], display_only: bool,
                *, return_bootloader: bool = False,
                cdc_acm: tuple[str, str, bytes] | None = None,
                trace_results: bool = False) -> bytes:
    if return_bootloader and not display_only:
        raise ValueError("bootloader return requires the display diagnostic")
    elf = busybox.read_bytes()[:20]
    if elf[:4] != b"\x7fELF" or elf[18:20] != b"\xb7\x00":
        raise ValueError("busybox must be an AArch64 ELF")
    with tempfile.TemporaryDirectory(prefix="sunfish-nfc-probe-") as temp:
        work = Path(temp)
        for directory in ("bin", "sbin", "modules", "proc", "sys", "dev", "tmp"):
            (work / directory).mkdir()
        shutil.copy2(busybox, work / "bin/busybox")
        for applet in ("sh", "mount", "tr" if display_only else "insmod",
                       "sleep", "dmesg", "grep", "tail", "cat", "readlink",
                       "uname", "reboot", "ln", "mkdir"):
            (work / f"bin/{applet}").symlink_to("busybox")
        for name, source in paths.items():
            shutil.copy2(source, work / f"modules/{name}.ko")
        init = work / "init"
        script = DISPLAY_INIT if display_only else INIT
        if cdc_acm is not None:
            if not return_bootloader or paths:
                raise ValueError("module check requires a separate bootloader-return display probe")
            check = cdc_acm_check(work, *cdc_acm)
            # Give an ACM reader time to configure raw mode before transmitting.
            script = script.replace(DISPLAY_SETUP, DISPLAY_SETUP + "{\n" + check +
                                    "} > /tmp/module-report 2>/dev/null\n", 1)
            script = script.replace("echo SUNFISH_DISPLAY_END",
                                    "cat /tmp/module-report\necho SUNFISH_DISPLAY_END")
        if trace_results:
            if not return_bootloader or paths:
                raise ValueError("trace summary requires a bootloader-return display probe")
            build_trace_summary(work / "bin/trace-summary")
            script = script.replace("echo SUNFISH_DISPLAY_END", """\
mount -t tracefs tracefs /sys/kernel/tracing 2>/dev/null || true
/bin/trace-summary /sys || echo fw_trace=unavailable
echo SUNFISH_DISPLAY_END""")
        if return_bootloader:
            helper = work / "bin/reboot-bootloader"
            subprocess.run(["aarch64-linux-gnu-gcc", "-nostdlib", "-static", "-s",
                            "-Wl,--build-id=none", "-o", str(helper),
                            str(Path(__file__).resolve().parents[1] / "reboot-bootloader.S")],
                           check=True)
            helper.chmod(0o755)
            script = script.replace("  reboot -f", "  reboot-bootloader || reboot -f", 1)
        init.write_text(script)
        init.chmod(0o755)
        for path in work.rglob("*"):
            os.utime(path, (0, 0), follow_symlinks=False)
        os.utime(work, (0, 0))
        listing = subprocess.run(["find", ".", "-print0"], cwd=work,
                                 check=True, stdout=subprocess.PIPE).stdout
        listing = b"\0".join(sorted(listing.rstrip(b"\0").split(b"\0"))) + b"\0"
        archive = subprocess.run(["cpio", "--null", "-o", "-H", "newc",
                                  "--owner", "0:0", "--reproducible"],
                                 cwd=work, input=listing, check=True,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout
        return gzip.compress(archive, compresslevel=9, mtime=0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel-out", type=Path, required=True)
    parser.add_argument("--display-only", action="store_true",
                        help="report panel, connector and touch state without loading NFC modules")
    parser.add_argument("--dtb", type=Path,
                        help="override Sunfish DTB for a bounded bootloader test")
    parser.add_argument("--busybox", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--lz4-frame", action="store_true",
                        help="use the standard LZ4 frame used by the stock boot image")
    parser.add_argument("--android-text-offset", type=lambda value: int(value, 0),
                        help="override the raw ARM64 Image text_offset in a temporary RAM probe")
    parser.add_argument("--trace-firmware", action="store_true",
                        help="enable early firmware request result tracing in the boot command line")
    parser.add_argument("--trace-firmware-source", action="store_true",
                        help="also trace filesystem paths and built-in/shared sources (requires a kernel with these events)")
    args = parser.parse_args()
    if args.trace_firmware_source and not args.trace_firmware:
        parser.error("--trace-firmware-source requires --trace-firmware")
    root = args.kernel_out.resolve()
    config = (root / "config").read_text()
    if args.display_only and (args.trace_firmware or args.dtb):
        parser.error("--display-only requires the staged DTB and does not collect firmware traces")
    required_config = ["CONFIG_USB_CONFIGFS_ACM=y"]
    if args.display_only:
        required_config.extend(["CONFIG_DRM_PANEL_SAMSUNG_AMS581VF01=y",
                                "CONFIG_TOUCHSCREEN_STMFTS=y", "CONFIG_DRM_MSM_DSI=y",
                                "CONFIG_DEVTMPFS=y", "CONFIG_MAGIC_SYSRQ=y"])
    else:
        required_config.append("CONFIG_NFC_ST_NCI_I2C=m")
    for required in required_config:
        if required not in config.splitlines():
            raise ValueError(f"kernel config lacks {required}")
    for tool in ("cpio", "mkbootimg", "avbtool", "lz4"):
        if not shutil.which(tool):
            raise ValueError(f"{tool} is required")
    if args.output.name != "boot.img":
        raise ValueError("AVB verification requires an output named boot.img")
    modules_dir = root / "lib/modules"
    releases = [p for p in modules_dir.iterdir() if p.is_dir()]
    if len(releases) != 1:
        raise ValueError("expected one staged kernel release")
    release = releases[0].name
    paths = {} if args.display_only else {
        "nfc": root.parent / "obj/net/nfc/nfc.ko",
        "nci": root.parent / "obj/net/nfc/nci/nci.ko",
        "st-nci": root.parent / "obj/drivers/nfc/st-nci/st-nci.ko",
        "st-nci_i2c": root.parent / "obj/drivers/nfc/st-nci/st-nci_i2c.ko",
    }
    for module in paths.values():
        if not module.is_file():
            raise ValueError(f"missing uncompressed module: {module}")
    initrd = make_initrd(args.busybox, paths, args.display_only)
    with tempfile.TemporaryDirectory(prefix="sunfish-boot-") as temp:
        work = Path(temp)
        image = root / "Image"
        dtb = args.dtb or root / "sm7150-google-sunfish.dtb"
        image_bytes = image.read_bytes()
        if image_bytes[56:60] != b"ARM\x64":
            raise ValueError("staged kernel lacks ARM64 Image header")
        if dtb.read_bytes()[:4] != b"\xd0\x0d\xfe\xed":
            raise ValueError("invalid Sunfish DTB")
        kernel = work / "Image.lz4"
        ramdisk = work / "initrd.gz"
        raw_image = image
        if args.android_text_offset is not None:
            if not 0 <= args.android_text_offset <= 0x200000 or args.android_text_offset % 4096:
                raise ValueError("android text offset must be page aligned and <= 0x200000")
            raw_image = work / "Image.android"
            patched = bytearray(image_bytes)
            struct.pack_into("<Q", patched, 8, args.android_text_offset)
            raw_image.write_bytes(patched)
        lz4_args = ["lz4"] + ([] if args.lz4_frame else ["-l"])
        subprocess.run(lz4_args + ["-12", "-f", str(raw_image), str(kernel)],
                       check=True, stdout=subprocess.DEVNULL)
        ramdisk.write_bytes(initrd)
        if kernel.stat().st_size >= 0x01000000 - 0x8000:
            raise ValueError("compressed kernel overlaps the advertised ramdisk offset")
        args.output.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run([
            "mkbootimg", "--header_version", "2", "--os_version", "13.0.0",
            "--os_patch_level", "2023-08", "--pagesize", "4096", "--base", "0",
            "--kernel_offset", "0x8000", "--ramdisk_offset", "0x01000000",
            "--second_offset", "0", "--tags_offset", "0x100",
            "--dtb_offset", "0x01f00000",
            "--cmdline", "rdinit=/init printk.devkmsg=on panic=10" +
            (" trace_event=firmware_request:result" +
             (",firmware_request:filesystem,firmware_request:source"
              if args.trace_firmware_source else "")
             if args.trace_firmware else ""),
            "--kernel", str(kernel), "--ramdisk", str(ramdisk),
            "--dtb", str(dtb), "-o", str(args.output),
        ], check=True)
        subprocess.run([
            "avbtool", "add_hash_footer", "--image", str(args.output),
            "--partition_name", "boot", "--partition_size", "67108864",
            "--algorithm", "NONE", "--hash_algorithm", "sha256",
            "--salt", "00",
        ], check=True)
        subprocess.run(["avbtool", "verify_image", "--image", str(args.output)], check=True)
    boot = args.output.read_bytes()
    print(f"boot image: {args.output} ({len(boot)} bytes)")
    print(f"kernel release: {release}")
    print(f"sha256: {hashlib.sha256(boot).hexdigest()}")


if __name__ == "__main__":
    main()
