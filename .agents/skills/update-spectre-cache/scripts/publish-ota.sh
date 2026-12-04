#!/usr/bin/env bash
# Build a SpectreOS system toplevel closure with staged in-tree apps, push signed
# delta layers to https://cache.spectre.foo, publish an OTA channel, and back up state.db.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: publish-ota.sh --device <pixel-4a|poco-f1> [OPTIONS]

Build (or reuse) a SpectreOS NixOS toplevel closure and publish it to https://cache.spectre.foo.

Options:
  --device DEVICE              Target device: pixel-4a or poco-f1 (required)
  --channel CHANNEL            OTA channel: p4a-stable, p4a-nightly, f1-stable, f1-nightly, or none
                               (default: p4a-stable for pixel-4a, f1-stable for poco-f1)
  --panel PANEL                Poco F1 panel: tianma or ebbg (default: tianma)
  --build-mode MODE            normal or debug (default: normal)
  --version VERSION            Release version label (default: <VERSION>-<short-sha>-<UTC-timestamp>)
  --toplevel STORE_PATH        Skip nix-build and push/publish an existing /nix/store/... toplevel
  --local-firmware             Pixel 4a: build with localSunfishFirmware=true (default, public-safe)
  --with-extracted-firmware    Pixel 4a: build with local context/pixel-4a firmware (PRIVATE DEV ONLY!)
  --public                     Omit developer SSH keys (SPECTRE_PUBLIC_RELEASE=1) and enforce --local-firmware
  --prebuilt-kernel PATH       Pixel 4a: pass prebuiltKernelPath to skip kernel compilation
  --no-build-deps              Push runtime closure only (omit --include-build-deps)
  --keep-last N                Auto-retire older non-pinned roots beyond N (default: 3)
  --jobs N                     Nix --cores value (default: nproc)
  --max-jobs N                 Nix --max-jobs value (default: 2)
  --gc                         Run `spectre-nix-cache gc` after push
  --dry-run                    Build/diff and run `spectre-nix-cache push --dry-run` without modifying R2
  -h, --help                   Show this help
EOF
}

script_dir=$(cd "$(dirname "$0")" && pwd -P)
repo=$(cd "$script_dir/../../../.." && pwd -P)
port="$repo/codes/os/spectre-nix"
cache_helper="$port/scripts/nix-cache.sh"

device=""
channel=""
panel="tianma"
build_mode="normal"
version=""
toplevel=""
local_firmware=true
public_release=false
prebuilt_kernel=""
include_build_deps=true
keep_last=3
jobs=${JOBS:-$(nproc)}
max_jobs=${MAX_JOBS:-2}
run_gc=false
dry_run=false

while (( $# > 0 )); do
  case "$1" in
    --device) device=${2:?Missing value for --device}; shift 2 ;;
    --channel) channel=${2:?Missing value for --channel}; shift 2 ;;
    --panel) panel=${2:?Missing value for --panel}; shift 2 ;;
    --build-mode) build_mode=${2:?Missing value for --build-mode}; shift 2 ;;
    --version) version=${2:?Missing value for --version}; shift 2 ;;
    --toplevel) toplevel=${2:?Missing value for --toplevel}; shift 2 ;;
    --local-firmware) local_firmware=true; shift ;;
    --with-extracted-firmware) local_firmware=false; shift ;;
    --public) public_release=true; local_firmware=true; shift ;;
    --prebuilt-kernel) prebuilt_kernel=${2:?Missing value for --prebuilt-kernel}; shift 2 ;;
    --no-build-deps) include_build_deps=false; shift ;;
    --keep-last) keep_last=${2:?Missing value for --keep-last}; shift 2 ;;
    --jobs) jobs=${2:?Missing value for --jobs}; shift 2 ;;
    --max-jobs) max_jobs=${2:?Missing value for --max-jobs}; shift 2 ;;
    --gc) run_gc=true; shift ;;
    --dry-run) dry_run=true; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 2 ;;
  esac
done

[[ "$device" == "pixel-4a" || "$device" == "poco-f1" ]] || {
  echo "Error: --device must be 'pixel-4a' or 'poco-f1'" >&2
  usage >&2
  exit 2
}
[[ "$build_mode" == "normal" || "$build_mode" == "debug" ]] || {
  echo "Error: --build-mode must be 'normal' or 'debug'" >&2
  exit 2
}
if [[ "$device" == "poco-f1" ]]; then
  [[ "$panel" == "tianma" || "$panel" == "ebbg" ]] || {
    echo "Error: --panel must be 'tianma' or 'ebbg'" >&2
    exit 2
  }
fi
if [[ -z "$channel" ]]; then
  if [[ "$device" == "pixel-4a" ]]; then
    channel="p4a-stable"
  else
    channel="f1-stable"
  fi
fi
case "$channel" in
  p4a-stable|p4a-nightly|f1-stable|f1-nightly|none) ;;
  *) echo "Error: unsupported --channel '$channel'" >&2; exit 2 ;;
esac
if [[ "$public_release" == true && "$device" == "pixel-4a" && "$local_firmware" != true ]]; then
  echo "Error: --public cannot be combined with --with-extracted-firmware" >&2
  exit 2
fi

cache_bin=$(bash "$cache_helper" bin)
[[ -n "$cache_bin" && -x "$cache_bin" ]] || {
  echo "Error: spectre-nix-cache binary not found (expected $repo/tools/nix-cache/dist/spectre-nix-cache)" >&2
  exit 1
}
cache_url=$("$cache_bin" url)
cache_pubkey=$("$cache_bin" pubkey)

store=${NIX_STORE_ROOT:-}
if [[ -z "$store" && ! -d /nix/store ]]; then
  store=$(realpath -m "$repo/codes/os/nix-store")
fi

store_args=()
nix_store_flags=()
if [[ -n "$store" ]]; then
  store_args=(--store "$store")
  nix_store_flags=(--store "$store" --option build-users-group "")
fi

if [[ -z "$version" ]]; then
  os_ver=$(tr -d '\n' < "$port/VERSION")
  short_sha=$(git -C "$repo" rev-parse --short HEAD 2>/dev/null || echo dev)
  stamp=$(date -u +%Y%m%d-%H%M)
  version="${os_ver}-${short_sha}-${stamp}"
fi

if [[ "$device" == "pixel-4a" ]]; then
  app_name="spectre-p4a"
else
  app_name="spectre-f1-${panel}"
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/spectre-ota-XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT

if [[ -z "$toplevel" ]]; then
  echo "=== [1/5] Staging in-tree SpectreOS apps & libs ==="
  mkdir -p "$work/src/codes/apps" "$work/src/codes/libs"
  rsync_safe() {
    local rc=0
    rsync -a --exclude=target --exclude=.git --exclude='.state.json*' "$@" || rc=$?
    [[ $rc -eq 0 || $rc -eq 24 ]] || return "$rc"
  }
  for app in wisp wallpaper updater polkit keyboard settings files calendar; do
    if [[ -d "$repo/codes/apps/$app" ]]; then
      rsync_safe "$repo/codes/apps/$app" "$work/src/codes/apps/"
    fi
  done
  for libdir in libbhoo libbhoo-wayland spectre-sdk; do
    if [[ -d "$repo/codes/libs/$libdir" ]]; then
      rsync_safe "$repo/codes/libs/$libdir" "$work/src/codes/libs/"
    fi
  done

  nix_args=(
    --argstr device "$device"
    --argstr buildMode "$build_mode"
    --argstr spectreSource "$work/src"
    --argstr cacheUrl "$cache_url"
    --argstr cachePublicKey "$cache_pubkey"
  )

  if [[ "$device" == "pixel-4a" ]]; then
    if [[ "$local_firmware" == true ]]; then
      nix_args+=(--argstr firmwarePath "" --arg localSunfishFirmware true)
    else
      echo "WARNING: building Pixel 4a with --with-extracted-firmware (contains non-redistributable blobs)." >&2
      pixel=${PIXEL_4A_ROOT:-$(realpath -m "$repo/context/pixel-4a")}
      firmware=${PIXEL_4A_FIRMWARE:-$repo/dist/os/build/pixel-4a/firmware}
      PIXEL_4A_ROOT="$pixel" bash "$port/scripts/stage-pixel4a-firmware.sh" "$firmware"
      nix_args+=(--argstr firmwarePath "$firmware")
    fi

    key=""
    if [[ "$public_release" == false ]]; then
      if [[ -n "${SSH_PUBLIC_KEY_FILE:-}" && -r "$SSH_PUBLIC_KEY_FILE" ]]; then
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
    fi
    nix_args+=(--argstr sshPublicKey "$key")
    if [[ -n "$prebuilt_kernel" ]]; then
      nix_args+=(--argstr prebuiltKernelPath "$(realpath "$prebuilt_kernel")")
    fi
  else
    (cd "$port/devices/poco-f1/firmware" && sha256sum -c SHA256SUMS >/dev/null)
    nix_args+=(--argstr panel "$panel")
  fi

  if [[ "$build_mode" == "debug" ]]; then
    mkdir -p "$work/rescue-src"
    rsync_safe "$repo/codes/utils/spectre-boot-rescue/" "$work/rescue-src/"
    nix_args+=(--argstr bootRescueSrc "$work/rescue-src")
  fi

  echo "=== [2/5] Building NixOS toplevel for $device ($app_name, mode=$build_mode) ==="
  (
    cd "$port"
    nix-build --keep-going --cores "$jobs" --max-jobs "$max_jobs" \
      "${nix_store_flags[@]}" \
      --option extra-substituters "$cache_url" \
      --option extra-trusted-public-keys "$cache_pubkey" \
      . "${nix_args[@]}" \
      -A config.system.build.toplevel \
      -o "$work/toplevel-result"
  )
  toplevel=$(readlink "$work/toplevel-result")
fi

[[ "$toplevel" == /nix/store/* ]] || {
  echo "Error: invalid toplevel store path: $toplevel" >&2
  exit 1
}

echo "=== [3/5] Verifying built closure ==="
nix-store "${store_args[@]}" --query --requisites "$toplevel" > "$work/requisites"
grep -Eq -- '-wisp-aarch64-unknown-linux-gnu-' "$work/requisites" || {
  echo "Error: wisp package not found in $toplevel closure (did spectreSource get staged?)" >&2
  exit 1
}
if [[ "$device" == "pixel-4a" && "$local_firmware" == true ]]; then
  if grep -Eq -- '-sunfish-(firmware-payload|early-firmware|firmware)(\.drv)?$|-(a615_zap|cdsp|modem)\.mbn$' "$work/requisites"; then
    echo "Error: public local-firmware closure still references legacy proprietary Sunfish firmware" >&2
    exit 1
  fi
fi
echo "Toplevel: $toplevel"
echo "Wisp pkg: $(grep -E -- '-wisp-aarch64-unknown-linux-gnu-' "$work/requisites" | head -n 1)"

diff_args=("${store_args[@]}")
push_args=(
  "${store_args[@]}"
  --app "$app_name"
  --version "$version"
  --arch aarch64-linux
  --auto-retire
  --keep-last "$keep_last"
)
if [[ "$include_build_deps" == true ]]; then
  diff_args+=(--include-build-deps)
  push_args+=(--include-build-deps)
fi
if [[ "$channel" != "none" ]]; then
  push_args+=(--publish-channel "$channel")
fi
if [[ "$dry_run" == true ]]; then
  push_args+=(--dry-run)
fi

echo "=== [4/5] Computing delta layers against $cache_url ==="
"$cache_bin" diff "${diff_args[@]}" "$toplevel"

echo "=== [5/5] Pushing to $cache_url (app=$app_name, version=$version, channel=$channel) ==="
"$cache_bin" push "${push_args[@]}" "$toplevel"

if [[ "$dry_run" == true ]]; then
  echo "Dry-run complete. Re-run without --dry-run to upload and publish."
  exit 0
fi

if [[ "$run_gc" == true ]]; then
  echo "=== Running R2 garbage collection ==="
  "$cache_bin" gc
fi

echo "=== Backing up state.db to R2 ==="
"$cache_bin" backup-db --to-r2

if [[ "$channel" != "none" ]]; then
  echo "=== Verifying live channel manifest ($cache_url/channels/$channel.json) ==="
  live_json=$(curl -fsSL "$cache_url/channels/$channel.json")
  printf '%s\n' "$live_json"
  live_toplevel=$(printf '%s' "$live_json" | jq -er .toplevel)
  [[ "$live_toplevel" == "$toplevel" ]] || {
    echo "Error: live channel toplevel ($live_toplevel) != pushed toplevel ($toplevel)" >&2
    exit 1
  }
  echo "Verified: $channel now points to $toplevel"
fi
