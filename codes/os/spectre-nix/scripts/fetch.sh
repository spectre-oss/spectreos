#!/usr/bin/env bash
# Prepare pinned mobile-nixos, initialize codes/kernel submodule if needed,
# and fetch/stage proprietary device firmware (kept strictly outside Git).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$root/../../.." && pwd -P)
device=${1:-all}
cd "$root"

pin=$(python3 -c 'import json; print(json.load(open("sources.json"))["mobile-nixos"]["baseRevision"])')

# 1. Prepare pinned mobile-nixos checkout
if [[ ! -f mobile-nixos/lib/eval-with-configuration.nix ]]; then
  rm -rf mobile-nixos
  mkdir -p mobile-nixos
  git init mobile-nixos
  git -C mobile-nixos remote add origin https://github.com/mobile-nixos/mobile-nixos
  git -C mobile-nixos fetch --depth 1 origin "$pin"
  git -C mobile-nixos switch -c spectre-nix FETCH_HEAD
  if grep -q 'make \$makeFlags "'\''\${makeFlagsArray\[@\]}" oldconfig' mobile-nixos/overlay/mobile-nixos/kernel/builder.nix 2>/dev/null; then
    patch -d mobile-nixos -p1 < common/patches/mobile-kernel-olddefconfig.patch
  fi
fi

# 2. Ensure unified mainline kernel submodule is initialized
if [[ ! -f "$repo/codes/kernel/Makefile" ]]; then
  echo "Initializing codes/kernel git submodule..."
  git -C "$repo" submodule update --init codes/kernel
fi

# 3. Device-specific proprietary firmware (never committed to Git)
if [[ "$device" == "all" || "$device" == "poco-f1" ]]; then
  fw_dir="devices/poco-f1/firmware"
  if [[ ! -f "$fw_dir/beryllium.tar.gz" || -L "$fw_dir/beryllium.tar.gz" ]]; then
    rm -f "$fw_dir/beryllium.tar.gz"
    url="https://gitlab.com/sdm845-mainline/firmware-xiaomi-beryllium/-/archive/d396d32118803235a58aab0d0bc3643256634a05/firmware-xiaomi-beryllium-d396d32118803235a58aab0d0bc3643256634a05.tar.gz"
    curl -fL --retry 3 "$url" -o "$fw_dir/beryllium.tar.gz.part"
    mv -f "$fw_dir/beryllium.tar.gz.part" "$fw_dir/beryllium.tar.gz"
  fi
  (cd "$fw_dir" && sha256sum -c SHA256SUMS)
fi

if [[ "$device" == "all" || "$device" == "pixel-4a" ]]; then
  pixel_root=${PIXEL_4A_ROOT:-$(realpath -m "$repo/context/pixel-4a")}
  if [[ -d "$pixel_root" ]]; then
    PIXEL_4A_ROOT="$pixel_root" bash scripts/stage-pixel4a-firmware.sh "${PIXEL_4A_FIRMWARE:-${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}/pixel-4a/firmware}"
  else
    echo "Note: PIXEL_4A_ROOT ($pixel_root) not present; skipping Pixel 4a firmware staging."
  fi
fi
