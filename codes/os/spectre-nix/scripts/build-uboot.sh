#!/usr/bin/env bash
# Fast out-of-tree U-Boot build script using the `codes/u-boot` submodule
# (`spectre-oss/spectre-uboot`).
#
# Usage:
#   scripts/build-uboot.sh pixel-4a [jobs]
set -euo pipefail

port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
uboot_dir=$(realpath "$port/../../u-boot")
device=${1:-pixel-4a}
jobs=${2:-$(nproc)}
out="${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}/uboot-$device"
build_dir="$out/obj"
stage_dir="$out/out"

if [[ ! -f "$uboot_dir/Makefile" ]]; then
  echo "error: codes/u-boot submodule is not initialized. Run: git submodule update --init codes/u-boot" >&2
  exit 1
fi

mkdir -p "$build_dir" "$stage_dir"

# If host lacks `dtc` in PATH, expose it from the local Nix store when present.
if ! command -v dtc >/dev/null 2>&1; then
  for store in "${NIX_STORE_ROOT:-}" "$port/../nix-store"; do
    [[ -n "$store" && -d "$store/nix/store" ]] || continue
    dtc_bin=$(ls "$store"/nix/store/*-dtc-*/bin/dtc 2>/dev/null | head -n 1 || true)
    ld_bin=$(ls "$store"/nix/store/*-glibc-*/lib/ld-linux-x86-64.so.2 2>/dev/null | head -n 1 || true)
    if [[ -x "$dtc_bin" && -x "$ld_bin" ]]; then
      shim_dir="$out/host-bin"
      mkdir -p "$shim_dir"
      lib_dirs=$(find "$store/nix/store" -maxdepth 2 \( -name '*-glibc-*' -o -name '*-dtc-*' \) -printf '%p/lib:' 2>/dev/null)
      cat > "$shim_dir/dtc" <<EOF
#!/usr/bin/env bash
exec "$ld_bin" --library-path "$lib_dirs" "$dtc_bin" "\$@"
EOF
      chmod +x "$shim_dir/dtc"
      export PATH="$shim_dir:$PATH"
      break
    fi
  done
fi

case "$device" in
  pixel-4a)
    make -C "$uboot_dir" O="$build_dir" CROSS_COMPILE=aarch64-linux-gnu- \
      qcom_defconfig qcom-phone.config tauchgang.config
    # Disable host-only OpenSSL signing inside host tools/mkimage (does not affect
    # any target U-Boot feature) so builds succeed on OpenSSL 3.6+/4.0 hosts where
    # legacy ENGINE_* symbols were removed.
    "$uboot_dir/scripts/config" --file "$build_dir/.config" \
      --disable TOOLS_LIBCRYPTO --disable TOOLS_KWBIMAGE --disable TOOLS_MKEFICAPSULE
    make -C "$uboot_dir" O="$build_dir" CROSS_COMPILE=aarch64-linux-gnu- olddefconfig
    make -C "$uboot_dir" O="$build_dir" CROSS_COMPILE=aarch64-linux-gnu- \
      -j"$jobs" CONFIG_DEFAULT_DEVICE_TREE=qcom/sm7150-google-sunfish

    cp -f "$build_dir/u-boot-nodtb.bin" "$stage_dir/u-boot-nodtb.bin"
    cp -f "$build_dir/dts/upstream/src/arm64/qcom/sm7150-google-sunfish.dtb" \
      "$stage_dir/sm7150-google-sunfish.dtb"

    python3 "$port/devices/pixel-4a/bootloader/package.py" pack \
      --uboot "$stage_dir/u-boot-nodtb.bin" \
      --dtb "$stage_dir/sm7150-google-sunfish.dtb" \
      --output "$stage_dir/u-boot-sm7150-google-sunfish.img" \
      --metadata "$stage_dir/build-info.json"

    (cd "$stage_dir" && sha256sum u-boot-sm7150-google-sunfish.img > SHA256SUMS)
    echo "Built and verified Pixel 4a U-Boot: $stage_dir/u-boot-sm7150-google-sunfish.img"
    ;;
  *)
    echo "error: unsupported U-Boot device '$device' (expected 'pixel-4a')" >&2
    exit 2
    ;;
esac
