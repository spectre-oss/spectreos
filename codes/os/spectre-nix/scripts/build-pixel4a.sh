#!/usr/bin/env bash
# Build SpectreOS for Google Pixel 4a (sunfish) from the unified codes/os/spectre-nix
# and codes/kernel tree, staging boot/ + rootfs.img ready for UMS or fastboot install.
set -euo pipefail

port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
pixel=${PIXEL_4A_ROOT:-$(realpath -m "$repo/context/pixel-4a")}
build_mode=${BUILD_MODE:-normal}
[[ "$build_mode" == "normal" || "$build_mode" == "debug" ]] || {
  echo "Error: unsupported BUILD_MODE='$build_mode' (expected 'normal' or 'debug')" >&2
  exit 2
}
build_dir=${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}
firmware=${PIXEL_4A_FIRMWARE:-$build_dir/pixel-4a/firmware}
out="$build_dir/pixel-4a/runs"
mkdir -p "$out"
prefix="run-${build_mode}"
if [[ "${SUNFISH_CACHE_INPUTS_ONLY:-0}" == 1 ]]; then
  prefix="cache-${build_mode}"
fi
run=$(mktemp -d "$out/$prefix-XXXXXXXX")

jobs=${JOBS:-$(nproc)}
max_jobs=${MAX_JOBS:-2}
store=${NIX_STORE_ROOT:-}
if [[ -z "$store" && ! -d /nix/store ]]; then
  store=$(realpath -m "$port/../nix-store")
fi

firmware_args=()
if [[ "${SUNFISH_BLOB_FREE_EXPERIMENT:-0}" == 1 ]]; then
  [[ "${SUNFISH_LOCAL_FIRMWARE:-0}" != 1 ]] || {
    echo "Blob-free experiment cannot use local device firmware" >&2
    exit 2
  }
  firmware=""
  firmware_args=(--arg blobFreeExperiment true)
  touch "$run/blob-free-experiment"
elif [[ "${SUNFISH_LOCAL_FIRMWARE:-0}" == 1 ]]; then
  firmware=""
  firmware_args=(--arg localSunfishFirmware true)
  touch "$run/local-firmware"
else
  PIXEL_4A_ROOT="$pixel" bash "$port/scripts/stage-pixel4a-firmware.sh" "$firmware"
fi

# Stage SpectreOS app sources so Wisp + Wallpaper + Updater + Keyboard + Settings + Files build in-tree
mkdir -p "$run/src/codes/apps" "$run/src/codes/libs"
rsync_safe() {
  local rc=0
  rsync -a --exclude=target --exclude=.git --exclude='.state.json*' "$@" || rc=$?
  [[ $rc -eq 0 || $rc -eq 24 ]] || return "$rc"
}
for app in wisp wallpaper updater polkit keyboard settings files calendar; do
  if [[ -d "$repo/codes/apps/$app" ]]; then
    rsync_safe "$repo/codes/apps/$app" "$run/src/codes/apps/"
  fi
done
for libdir in libbhoo libbhoo-wayland spectre-sdk; do
  if [[ -d "$repo/codes/libs/$libdir" ]]; then
    rsync_safe "$repo/codes/libs/$libdir" "$run/src/codes/libs/"
  fi
done

cache_bin=$(bash "$port/scripts/nix-cache.sh" bin || true)
cache_url=
cache_pubkey=
nix_flags=(--keep-going --cores "$jobs" --max-jobs "$max_jobs")
if [[ -n "$store" ]]; then
  nix_flags+=(--store "$store" --option build-users-group "")
fi
if [[ -n "$cache_bin" ]]; then
  cache_url=$("$cache_bin" url)
  cache_pubkey=$("$cache_bin" pubkey)
  nix_flags+=(--option extra-substituters "$cache_url" --option extra-trusted-public-keys "$cache_pubkey")
fi

key=
if [[ "${SPECTRE_PUBLIC_RELEASE:-0}" == 1 ]]; then
  : # Public images never copy developer keys.
elif [[ -n "${SSH_PUBLIC_KEY_FILE:-}" && -r "$SSH_PUBLIC_KEY_FILE" ]]; then
  key=$(<"$SSH_PUBLIC_KEY_FILE")
else
  for candidate in \
    "$HOME/Keys/pixel-4a-authorized.pub" \
    "$HOME/Keys/pixel-4a.pub" \
    "$HOME/.ssh/id_ed25519.pub"; do
    if [[ -r "$candidate" ]]; then
      key=$(<"$candidate")
      break
    fi
  done
fi

args=(
  --argstr device pixel-4a
  --argstr buildMode "$build_mode"
  --argstr firmwarePath "$firmware"
  "${firmware_args[@]}"
  --argstr spectreSource "$run/src"
  --argstr sshPublicKey "$key"
  --argstr cacheUrl "$cache_url"
  --argstr cachePublicKey "$cache_pubkey"
)
if [[ "$build_mode" == "debug" ]]; then
  mkdir -p "$run/rescue-src"
  rsync_safe "$repo/codes/utils/spectre-boot-rescue/" "$run/rescue-src/"
  args+=(--argstr bootRescueSrc "$run/rescue-src")
fi
if [[ -n "${PREBUILT_KERNEL:-}" ]]; then
  args+=(--argstr prebuiltKernelPath "$(realpath "$PREBUILT_KERNEL")")
fi

eval_flags=()
[[ -n "$store" ]] && eval_flags=(--store "$store" --option build-users-group "")
cd "$port"
if [[ "${SUNFISH_BLOB_FREE_EXPERIMENT:-0}" == 1 ]]; then
  toplevel_drv=$(nix-instantiate "${eval_flags[@]}" . "${args[@]}" \
    -A config.system.build.toplevel --add-root "$run/blob-free-toplevel.drv")
  audit_args=()
  [[ -n "$store" ]] && audit_args=(--store "$store")
  python3 "$port/devices/pixel-4a/firmware/audit-derivation-firmware.py" \
    "${audit_args[@]}" "$toplevel_drv"
fi
nix-build "${nix_flags[@]}" . "${args[@]}" -A config.mobile.boot.stage-1.kernel.package -o "$run/kernel-result"
nix-build "${nix_flags[@]}" . "${args[@]}" -A config.system.build.initialRamdisk -o "$run/initrd-result"
nix-build "${nix_flags[@]}" . "${args[@]}" -A config.system.build.toplevel -o "$run/toplevel-result"

if [[ "${SUNFISH_CACHE_INPUTS_ONLY:-0}" == 1 ]]; then
  nix-instantiate "${eval_flags[@]}" . "${args[@]}" -A config.mobile.generatedFilesystems.rootfs.output \
    --add-root "$run/rootfs-recipe" >/dev/null
else
  nix-build "${nix_flags[@]}" . "${args[@]}" -A config.mobile.generatedFilesystems.rootfs.output -o "$run/rootfs-result"
fi
nix-instantiate "${eval_flags[@]}" --eval --strict --json . "${args[@]}" -A config.boot.kernelParams \
  > "$run/kernel-params.json"

resolve_out() {
  local link=$1
  local target
  target=$(readlink "$link")
  if [[ -n "$store" && ! -e "$target" && -e "$store$target" ]]; then
    printf '%s\n' "$store$target"
  else
    printf '%s\n' "$target"
  fi
}

kernel_out=$(resolve_out "$run/kernel-result")
initrd_out=$(resolve_out "$run/initrd-result")
if [[ "${SUNFISH_BLOB_FREE_EXPERIMENT:-0}" == 1 ]]; then
  python3 "$port/devices/pixel-4a/firmware/audit-initrd-firmware.py" \
    "$initrd_out/initrd"
  toplevel_out=$(resolve_out "$run/toplevel-result")
  audit_args=()
  if [[ -n "$store" ]]; then
    audit_args=(--store "$store")
    toplevel_out=${toplevel_out#"$store"}
  fi
  python3 "$port/devices/pixel-4a/firmware/audit-closure-firmware.py" \
    "${audit_args[@]}" "$toplevel_out"
fi

# Staged app/rescue source trees have already been imported into the Nix store.
rm -rf "$run/src" "$run/rescue-src"

mkdir -p "$run/boot/spectreos" "$run/boot/loader/entries" "$run/boot/EFI/BOOT"
toplevel_out=$(resolve_out "$run/toplevel-result")
systemd_out=$(resolve_out "$toplevel_out/systemd")
efi_loader="$systemd_out/lib/systemd/boot/efi/systemd-bootaa64.efi"
[[ -s "$efi_loader" ]] || {
  echo "Missing ARM64 systemd-boot in the Nix system closure: $efi_loader" >&2
  exit 1
}
install -m 0644 "$efi_loader" "$run/boot/EFI/BOOT/BOOTAA64.EFI"
cp --reflink=auto "$initrd_out/initrd" "$run/boot/spectreos/initrd"
if [[ -f "$kernel_out/vmlinuz.efi" ]]; then
  cp "$kernel_out/vmlinuz.efi" "$run/boot/spectreos/vmlinuz"
else
  cp "$kernel_out/vmlinuz" "$run/boot/spectreos/vmlinuz"
fi
cp "$kernel_out/dtbs/qcom/sm7150-google-sunfish.dtb" "$run/boot/spectreos/sm7150-google-sunfish.dtb"

python3 - "$run" <<'PY'
import json, sys
from pathlib import Path
run = Path(sys.argv[1])
args = " ".join(json.loads((run / "kernel-params.json").read_text()))
(run / "boot/loader/entries/spectreos.conf").write_text(
    "title SpectreOS (Pixel 4a)\n"
    "linux /spectreos/vmlinuz\n"
    "initrd /spectreos/initrd\n"
    "devicetree /spectreos/sm7150-google-sunfish.dtb\n"
    f"options {args}\n"
)
PY

if [[ "${SUNFISH_CACHE_INPUTS_ONLY:-0}" == 1 ]]; then
  printf '%s\n' "$build_mode" > "$run/build-mode"
  if [[ -n "${SUNFISH_CACHE_RUN_FILE:-}" ]]; then
    printf '%s\n' "$run" > "$SUNFISH_CACHE_RUN_FILE"
  fi
  echo "Pixel 4a package build prepared: $run"
  exit 0
fi

# Symlink rootfs.img into the Nix store output instead of duplicating ~6 GB on ext4.
rootfs_out=$(resolve_out "$run/rootfs-result")
for img in "$rootfs_out"/rootfs.img*; do
  ln -sfn "$img" "$run/$(basename "$img")"
done
python3 "$port/scripts/verify-sunfish-generation.py" "$run"
touch "$run/image-ready"
printf '%s\n' "$build_mode" > "$run/build-mode"
ln -sfn "$(basename "$run")" "$out/latest-${build_mode}"
ln -sfn "$(basename "$run")" "$out/latest"

# Prune superseded run directories for this buildMode (keep latest-normal and latest-debug).
keep_normal=$(readlink "$out/latest-normal" 2>/dev/null || true)
keep_debug=$(readlink "$out/latest-debug" 2>/dev/null || true)
cur_name=$(basename "$run")
for old_run in "$out"/run-*; do
  [[ -d "$old_run" ]] || continue
  old_name=$(basename "$old_run")
  [[ "$old_name" == "$cur_name" || "$old_name" == "$keep_normal" || "$old_name" == "$keep_debug" ]] && continue
  old_mode=$(cat "$old_run/build-mode" 2>/dev/null || true)
  if [[ "$old_mode" == "$build_mode" || "$old_name" == run-"${build_mode}"-* ]]; then
    old_rootfs=$(readlink "$old_run/rootfs-result" 2>/dev/null || true)
    rm -rf "$old_run"
    if [[ -n "$old_rootfs" && "$old_rootfs" != "$(readlink "$run/rootfs-result")" ]]; then
      nix-store "${eval_flags[@]}" --delete "$old_rootfs" >/dev/null 2>&1 || true
    fi
  fi
done
echo "Pixel 4a unified build complete (${build_mode}): $run"
