#!/usr/bin/env python3
"""Verify the exact files in a generated Sunfish root filesystem before release."""

import hashlib
import pathlib
import re
import subprocess
import sys
import tempfile

run = pathlib.Path(sys.argv[1])
image = (pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else run / "rootfs.img").resolve(strict=True)
system = (run / "toplevel-result").readlink().as_posix()


def debugfs(command):
    return subprocess.run(
        ["debugfs", "-R", command, str(image)], check=True, capture_output=True, text=True
    ).stdout


def link_at(directory, name):
    value = debugfs(f"stat {directory}/{name}")
    target = re.search(r'Fast link dest: "(/nix/store/[^"]+)"', value)
    if target is None:
        # Ext4 symlinks longer than 60 bytes store the target in a data block.
        value = debugfs(f"cat {directory}/{name}").strip()
        if re.fullmatch(r"/nix/store/[A-Za-z0-9_.+/-]+", value):
            return value
        raise SystemExit(f"Missing {name} link for {directory} in rootfs")
    return target[1]


kernel = link_at(system, "kernel")
initrd = link_at(system, "initrd")
modules = link_at(system, "kernel-modules")
systemd = link_at(system, "systemd")
kernel_dir = kernel.rsplit("/", 1)[0]
if link_at(modules, "lib") != f"{kernel_dir}/lib":
    raise SystemExit("The installed module tree does not link to the staged kernel")
module_versions = debugfs(f"ls -p {modules}/lib/modules")
versions = re.findall(r"/040\d{3}/\d+/\d+/([^/]+)//", module_versions)
versions = [version for version in versions if version not in {".", ".."}]
if len(versions) != 1 or "Type: regular" not in debugfs(
    f"stat {modules}/lib/modules/{versions[0]}/modules.dep"
):
    raise SystemExit("Rootfs does not contain exactly one complete kernel module tree")
module_dir = f"lib/modules/{versions[0]}"
wireless = re.search(
    r"^(kernel/net/wireless/cfg80211\.ko(?:\.(?:zst|xz|gz))?):",
    debugfs(f"cat {modules}/{module_dir}/modules.dep"),
    re.MULTILINE,
)
if wireless is None:
    raise SystemExit("The Sunfish kernel module tree has no cfg80211 dependency entry")


def extract(temp, name, target):
    extracted = pathlib.Path(temp) / name
    debugfs(f'dump {target} "{extracted}"')
    if not extracted.is_file() or not extracted.stat().st_size:
        raise SystemExit(f"Missing {target} in rootfs")
    return extracted


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").digest()

with tempfile.TemporaryDirectory() as temp:
    for name, target in (
        ("vmlinuz", kernel),
        ("initrd", initrd),
        ("sm7150-google-sunfish.dtb", f"{kernel_dir}/dtbs/qcom/sm7150-google-sunfish.dtb"),
        ("BOOTAA64.EFI", f"{systemd}/lib/systemd/boot/efi/systemd-bootaa64.efi"),
    ):
        staged = (run / "boot/EFI/BOOT" / name if name == "BOOTAA64.EFI"
                  else run / "boot/spectreos" / name)
        if digest(extract(temp, name, target)) != digest(staged):
            raise SystemExit(f"Staged {name} does not match the rootfs generation")

    module = f"{module_dir}/{wireless[1]}"
    kernel_module = extract(temp, "built-cfg80211", f"{kernel_dir}/{module}")
    system_module = extract(temp, "loaded-cfg80211", f"{modules}/{module}")
    if digest(kernel_module) != digest(system_module):
        raise SystemExit("The cfg80211 module does not match the installed kernel package")
print(f"Verified Sunfish boot files and cfg80211 for {system}")
