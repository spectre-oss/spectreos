#!/usr/bin/env bash
# Helper for integrating tools/nix-cache (SPECTRE_NIX_CACHE_BIN) into spectre-nix builds.
set -euo pipefail

script_dir=$(cd "$(dirname "$0")" && pwd -P)
f1_root=$(cd "$script_dir/.." && pwd -P)
default_bin="$f1_root/../../../tools/nix-cache/dist/spectre-nix-cache"

resolve_bin() {
  if [[ -n "${SPECTRE_NIX_CACHE_BIN:-}" ]]; then
    if [[ ! -x "$SPECTRE_NIX_CACHE_BIN" ]]; then
      echo "error: SPECTRE_NIX_CACHE_BIN is not executable: $SPECTRE_NIX_CACHE_BIN" >&2
      return 1
    fi
    printf '%s\n' "$SPECTRE_NIX_CACHE_BIN"
    return 0
  fi
  if [[ -x "$default_bin" ]]; then
    realpath "$default_bin"
    return 0
  fi
  return 0
}

cmd=${1:-}
shift || true

case "$cmd" in
  bin)
    resolve_bin
    ;;
  url)
    bin=$(resolve_bin)
    [[ -n "$bin" ]] && "$bin" url
    ;;
  pubkey)
    bin=$(resolve_bin)
    [[ -n "$bin" ]] && "$bin" pubkey
    ;;
  push)
    bin=$(resolve_bin)
    if [[ -z "$bin" || "${SPECTRE_NIX_CACHE_PUSH:-1}" == "0" ]]; then
      exit 0
    fi
    app=${1:?Usage: nix-cache.sh push <app> <version> <target...>}
    ver=${2:?Usage: nix-cache.sh push <app> <version> <target...>}
    shift 2
    store_args=()
    if [[ -n "${NIX_STORE_ROOT:-}" ]]; then
      store_args=(--store "$NIX_STORE_ROOT")
    fi
    channel_args=()
    if [[ -n "${SPECTRE_NIX_CACHE_CHANNEL:-}" ]]; then
      channel_args=(--publish-channel "$SPECTRE_NIX_CACHE_CHANNEL")
    fi
    exec "$bin" push "${store_args[@]}" --include-build-deps \
      --app "$app" --version "$ver" --arch aarch64-linux \
      --auto-retire --keep-last "${SPECTRE_NIX_CACHE_KEEP_LAST:-3}" \
      "${channel_args[@]}" "$@"
    ;;
  diff)
    bin=$(resolve_bin)
    if [[ -z "$bin" ]]; then
      echo "error: SPECTRE_NIX_CACHE_BIN not set and $default_bin not found" >&2
      exit 1
    fi
    store_args=()
    if [[ -n "${NIX_STORE_ROOT:-}" ]]; then
      store_args=(--store "$NIX_STORE_ROOT")
    fi
    exec "$bin" diff "${store_args[@]}" --include-build-deps "$@"
    ;;
  *)
    echo "Usage: nix-cache.sh {bin|url|pubkey|push|diff} [args...]" >&2
    exit 2
    ;;
esac
