#!/usr/bin/env bash
# Run the development installer against a cache plan and assemble an offline test image.
set -euo pipefail

installer=${1:?Usage: test-sunfish-cache.sh INSTALLER PLAN STORE BOOT_RUN OUTPUT_DIRECTORY}
plan=${2:?Specify the trusted local cache plan}
store=${3:?Specify a private Nix store}
boot=${4:?Specify the NixOS build run that supplied the plan}
output=${5:?Specify a directory for the Fastboot test image}
port=$(cd "$(dirname "$0")/.." && pwd -P)
installer=$(realpath -e "$installer")
[[ $(jq -er .system "$plan") == "$(readlink "$boot/toplevel-result")" ]] || {
  echo "Boot files and cache plan belong to different NixOS systems" >&2
  exit 1
}
rootfs=$("$installer" --test-nix-cache "$plan" "$(realpath -m "$store")")
python3 "$port/scripts/verify-sunfish-generation.py" "$boot" "$rootfs/rootfs.img"
mkdir -- "$output"
"$installer" --assemble-sunfish-boot "$boot/boot-cache" "$rootfs/rootfs.img" "$output/userdata.sparse"
