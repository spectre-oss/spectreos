#!/usr/bin/env bash
# Rebase the unified `codes/kernel` submodule (spectre-oss/spectre-kernel) onto
# any newer upstream Torvalds mainline tag (e.g. v7.1, v7.2, v7.3, v7.4-rc4).
#
# How it works:
#   1. Fetches the target Torvalds mainline tag (--depth=1) without downloading 20y history.
#   2. Creates a clean root commit `base-<TAG>` matching the exact upstream tree.
#   3. Creates branch `rebase-<TAG>` and replays all SpectreOS commits (`<old-base>..HEAD`)
#      cleanly onto `base-<TAG>` with `git rebase --onto`.
#   4. Never force-pushes or mutates `main` until you verify builds and merge/reset explicitly.
#
# Usage:
#   scripts/update-kernel-upstream.sh <torvalds-tag>   # e.g. v7.1 or v7.3
#   scripts/update-kernel-upstream.sh --list           # list latest upstream v7.* tags
set -euo pipefail

port=$(cd "$(dirname "$0")/.." && pwd -P)
kdir=$(realpath "$port/../../kernel")
upstream_url=${LINUX_UPSTREAM_URL:-https://github.com/torvalds/linux.git}

if [[ "${1:-}" == "--list" ]]; then
  git ls-remote --tags "$upstream_url" 'refs/tags/v7.*' | grep -v '\^{}' | awk '{print $2}' | sed 's|refs/tags/||' | sort -V | tail -n 25
  exit 0
fi

target_tag=${1:?Usage: $0 <torvalds-tag|--list>}

if [[ -n "$(git -C "$kdir" status --porcelain)" ]]; then
  echo "error: codes/kernel has uncommitted changes; commit or stash them first." >&2
  exit 1
fi

# Find current base-* tag (root commit marking upstream mainline base)
old_base=$(git -C "$kdir" tag -l 'base-*' --merged HEAD | sort -V | tail -n 1)
if [[ -z "$old_base" ]]; then
  echo "error: could not locate current base-* tag in codes/kernel" >&2
  exit 1
fi

if ! git -C "$kdir" remote get-url upstream >/dev/null 2>&1; then
  git -C "$kdir" remote add upstream "$upstream_url"
fi

echo "Current upstream base tag: $old_base"
echo "Commits to replay ($(git -C "$kdir" rev-list --count "$old_base..HEAD")):"
git -C "$kdir" log --oneline --reverse "$old_base..HEAD"

echo "Fetching upstream Torvalds tag $target_tag (--depth=1)..."
git -C "$kdir" fetch --depth 1 upstream "refs/tags/$target_tag:refs/tags/upstream-$target_tag"
upstream_sha=$(git -C "$kdir" rev-parse "upstream-$target_tag^{commit}")
upstream_tree=$(git -C "$kdir" rev-parse "upstream-$target_tag^{tree}")

new_base_tag="base-$target_tag"
if git -C "$kdir" rev-parse -q --verify "refs/tags/$new_base_tag" >/dev/null; then
  new_base=$(git -C "$kdir" rev-parse "refs/tags/$new_base_tag")
else
  new_base=$(git -C "$kdir" commit-tree "$upstream_tree" \
    -m "Linux $target_tag (upstream torvalds/linux $upstream_sha)")
  git -C "$kdir" tag -a "$new_base_tag" "$new_base" \
    -m "Upstream Torvalds mainline $target_tag ($upstream_sha)"
fi

branch="rebase-$target_tag"
git -C "$kdir" checkout -B "$branch" HEAD
echo "Rebasing SpectreOS commits ($old_base..HEAD) onto $new_base_tag ($new_base)..."
git -C "$kdir" rebase --onto "$new_base" "$old_base"

echo ""
echo "Rebase onto $target_tag completed on branch '$branch'!"
echo "Next steps:"
echo "  1. Test build: codes/os/spectre-nix/scripts/build-kernel.sh poco-f1"
echo "  2. Test build: codes/os/spectre-nix/scripts/build-kernel.sh pixel-4a"
echo "  3. Update kernelVersion in codes/os/spectre-nix/common/kernel-builder.nix"
echo "  4. Move main to $branch and push codes/kernel, then commit updated submodule SHA in spectreos."
