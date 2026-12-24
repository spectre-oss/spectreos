#!/usr/bin/env bash
# Fast out-of-tree incremental kernel build script for active driver development
# in `codes/kernel` using the configs managed in `codes/os/spectre-nix/kernel/configs/`.
#
# Usage:
#   scripts/build-kernel.sh poco-f1 [jobs]
#   scripts/build-kernel.sh pixel-4a [jobs]
set -euo pipefail

port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
kdir=$(realpath "$port/../../kernel")
cfg="$port/kernel/configs"
device=${1:?Usage: $0 <poco-f1|pixel-4a> [jobs]}
jobs=${2:-$(nproc)}
out="${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}/kernel-$device"
build_dir="$out/obj"
stage_dir="$out/out"

if [[ ! -f "$kdir/Makefile" ]]; then
  echo "error: codes/kernel submodule is not initialized. Run: git submodule update --init codes/kernel" >&2
  exit 1
fi

mkdir -p "$build_dir" "$stage_dir"

# If host lacks /usr/bin/bc (needed by kernel/time/timeconst.bc), wire a wrapper
# from the local Nix store when present so host kernel builds work out of the box.
if ! command -v bc >/dev/null 2>&1; then
  for store in "${NIX_STORE_ROOT:-}" "$port/../nix-store"; do
    [[ -n "$store" && -d "$store/nix/store" ]] || continue
    bc_bin=$(ls "$store"/nix/store/*-bc-*/bin/bc 2>/dev/null | head -n 1 || true)
    ld_bin=$(ls "$store"/nix/store/*-glibc-*/lib/ld-linux-x86-64.so.2 2>/dev/null | head -n 1 || true)
    if [[ -x "$bc_bin" && -x "$ld_bin" ]]; then
      shim_dir="$out/host-bin"
      mkdir -p "$shim_dir"
      lib_dirs=$(find "$store/nix/store" -maxdepth 2 \( -name '*-glibc-*' -o -name '*-readline-*' -o -name '*-ncurses-*' \) -printf '%p/lib:' 2>/dev/null)
      cat > "$shim_dir/bc" <<EOF
#!/usr/bin/env bash
exec "$ld_bin" --library-path "$lib_dirs" "$bc_bin" "\$@"
EOF
      chmod +x "$shim_dir/bc"
      export PATH="$shim_dir:$PATH"
      break
    fi
  done
fi

case "$device" in
  poco-f1)
    {
      cat "$cfg/base-aarch64.config"
      sed -e 's/=m$/=y/' -e '/^CONFIG_LOCALVERSION=/d' "$cfg/sdm845.config"
      cat "$cfg/common-nixos.config"
      cat "$cfg/beryllium.config"
      cat "$cfg/beryllium-fingerprint.config"
      cat "$cfg/beryllium-ir.config"
    } > "$build_dir/.config"
    make -C "$kdir" O="$build_dir" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- LOCALVERSION="" olddefconfig
    make -C "$kdir" O="$build_dir" ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu- LOCALVERSION="" -j"$jobs" \
      Image.gz qcom/sdm845-xiaomi-beryllium-tianma.dtb qcom/sdm845-xiaomi-beryllium-ebbg.dtb
    install -m 644 "$build_dir/arch/arm64/boot/Image.gz" "$stage_dir/Image.gz"
    install -m 644 "$build_dir/arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-tianma.dtb" "$stage_dir/"
    install -m 644 "$build_dir/arch/arm64/boot/dts/qcom/sdm845-xiaomi-beryllium-ebbg.dtb" "$stage_dir/"
    install -m 644 "$build_dir/.config" "$stage_dir/config"
    echo "Poco F1 kernel built at $stage_dir"
    ;;
  pixel-4a)
    {
      cat "$cfg/sm7150-sunfish-base.config"
      cat "$cfg/common-nixos.config"
      cat "$cfg/sm7150-sunfish.config"
    } > "$build_dir/.config"
    if [[ -d /usr/lib/llvm22/bin ]]; then
      export PATH="/usr/lib/llvm22/bin:$PATH"
    fi
    for tool in clang ld.lld llvm-ar llvm-nm llvm-objcopy llvm-objdump llvm-readelf llvm-strip depmod; do
      command -v "$tool" >/dev/null || { echo "Missing Sunfish kernel build tool: $tool" >&2; exit 1; }
    done
    # Keep the compiler, linker, and ELF tools on the same LLVM toolchain.
    tc=(LLVM=1 DEPMOD="$(command -v depmod)")
    export KBUILD_BUILD_USER=spectreos KBUILD_BUILD_HOST=sunfish
    make -C "$kdir" O="$build_dir" ARCH=arm64 "${tc[@]}" LOCALVERSION="" olddefconfig
    grep -qx 'CONFIG_CFI=y' "$build_dir/.config" || {
      echo "Sunfish release requires Clang CFI support" >&2
      exit 1
    }
    krel=$(make -s -C "$kdir" O="$build_dir" ARCH=arm64 "${tc[@]}" LOCALVERSION="" kernelrelease)
    make -C "$kdir" O="$build_dir" ARCH=arm64 "${tc[@]}" LOCALVERSION="" -j"$jobs" vmlinuz.efi qcom/sm7150-google-sunfish.dtb modules
    python3 - "$build_dir/arch/arm64/boot/Image" <<'PY'
import pathlib, struct, sys
image = pathlib.Path(sys.argv[1])
header = image.open('rb').read(64)
if len(header) != 64 or header[56:60] != b'ARM\x64':
    raise SystemExit('Sunfish Image lacks an ARM64 header')
expected = struct.unpack_from('<Q', header, 16)[0]
actual = image.stat().st_size
if expected < actual or expected > 128 * 1024 * 1024:
    raise SystemExit(f'Sunfish Image length {actual} exceeds invalid memory size {expected}')
PY
    rm -rf "$stage_dir/lib"
    make -C "$kdir" O="$build_dir" ARCH=arm64 "${tc[@]}" LOCALVERSION="" INSTALL_MOD_PATH="$stage_dir" INSTALL_MOD_STRIP=1 modules_install
    rm -f "$stage_dir/lib/modules/$krel/build"
    test -s "$stage_dir/lib/modules/$krel/modules.dep"
    install -m 755 "$build_dir/arch/arm64/boot/vmlinuz.efi" "$stage_dir/vmlinuz"
    install -m 644 "$build_dir/arch/arm64/boot/Image" "$stage_dir/Image"
    install -m 644 "$build_dir/arch/arm64/boot/dts/qcom/sm7150-google-sunfish.dtb" "$stage_dir/"
    install -m 644 "$build_dir/.config" "$stage_dir/config"
    (
      cd "$stage_dir"
      find Image vmlinuz sm7150-google-sunfish.dtb config lib -type f -print0 |
        LC_ALL=C sort -z | xargs -0 sha256sum > SHA256SUMS
    )
    echo "Pixel 4a kernel ($krel) built at $stage_dir"
    ;;
  *)
    echo "error: unsupported device '$device' (expected poco-f1 or pixel-4a)" >&2
    exit 2
    ;;
esac
