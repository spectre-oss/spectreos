#!/usr/bin/env bash
# Prebuild memory-heavy WebKit sequentially, then parallelize smaller packages.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$(cd ../../.. && pwd -P)
build_dir="${SPECTRE_OS_BUILD_DIR:-$repo/dist/os/build}"
store="${NIX_STORE_ROOT:-$(realpath ../nix-store)}"
mkdir -p "$build_dir/roots"

cache_flags=()
cache_bin=$(bash scripts/nix-cache.sh bin)
if [[ -n "$cache_bin" ]]; then
  cache_url=$("$cache_bin" url)
  cache_pubkey=$("$cache_bin" pubkey)
  cache_flags=(--option extra-substituters "$cache_url" --option extra-trusted-public-keys "$cache_pubkey")
fi

nix-build --keep-going --store "$store" --option build-users-group '' \
  "${cache_flags[@]}" \
  --cores 4 --max-jobs 1 . -A pkgs.webkitgtk_4_1 -A pkgs.webkitgtk_6_0 \
  -o "$build_dir/roots/managed-webkit"

if [[ -n "$cache_bin" && "${SPECTRE_NIX_CACHE_PUSH:-1}" != "0" ]]; then
  ver="$(python3 scripts/version.py)-$(git rev-parse --short HEAD 2>/dev/null || echo dev)"
  webkit_targets=()
  for link in "$build_dir/roots/managed-webkit" "$build_dir/roots/managed-webkit"-*; do
    [[ -L "$link" ]] && webkit_targets+=("$link")
  done
  if [[ ${#webkit_targets[@]} -gt 0 ]]; then
    NIX_STORE_ROOT="$store" SPECTRE_NIX_CACHE_CHANNEL="" \
      bash scripts/nix-cache.sh push spectre-f1-webkit "$ver" "${webkit_targets[@]}"
  fi
fi

NIX_STORE_ROOT="$store" make build JOBS=3 MAX_JOBS=2
