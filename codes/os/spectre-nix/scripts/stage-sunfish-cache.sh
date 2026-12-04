#!/usr/bin/env bash
# Stage the inputs of the Sunfish filesystem derivation, excluding its image output.
set -euo pipefail

run=${1:?Usage: stage-sunfish-cache.sh RUN|--build MANIFEST [local-cache-directory|r2]}
manifest=${2:?Specify the output manifest path}
target=${3:-}
port=$(cd "$(dirname "$0")/.." && pwd -P)
repo=$(cd "$port/../../.." && pwd -P)
store=${NIX_STORE_ROOT:-auto}
if [[ "$store" == auto && ! -d /nix/store ]]; then
  store="$repo/codes/os/nix-store"
fi
query=(nix-store --store "$store" --query)
nix_cli=(nix --extra-experimental-features nix-command)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
if [[ "$run" == --build ]]; then
  if [[ -z "${PREBUILT_KERNEL:-}" ]]; then
    : "${SUNFISH_KERNEL_RUN_ID:?Set the exact Sunfish kernel run ID or provide PREBUILT_KERNEL}"
    [[ "$SUNFISH_KERNEL_RUN_ID" =~ ^[0-9]+$ ]]
    gh run view "$SUNFISH_KERNEL_RUN_ID" -R spectre-oss/spectreos --json workflowName,jobs --jq \
      'select(.workflowName == "Pixel 4a image build and release") | .jobs[] | select(.name == "kernel") | .conclusion' |
      grep -qx success
    PREBUILT_KERNEL="$work/sunfish-kernel"
    gh run download "$SUNFISH_KERNEL_RUN_ID" -R spectre-oss/spectreos -n sunfish-kernel -D "$PREBUILT_KERNEL"
  fi
  (cd "$PREBUILT_KERNEL" && sha256sum -c SHA256SUMS)
  PREBUILT_KERNEL="$PREBUILT_KERNEL" BUILD_MODE=normal SPECTRE_PUBLIC_RELEASE=1 \
    SUNFISH_LOCAL_FIRMWARE=1 SUNFISH_CACHE_INPUTS_ONLY=1 SUNFISH_CACHE_RUN_FILE="$work/run" bash "$port/scripts/build-pixel4a.sh"
  run=$(cat "$work/run")
fi
test "$(cat "$run/build-mode")" = normal
local_firmware=false
if [[ -f "$run/local-firmware" ]]; then
  local_firmware=true
fi
if [[ "$target" == r2 ]]; then
  : "${SPECTRE_SUNFISH_REDISTRIBUTION_AUDITED:?Set to 1 after auditing the exact Nix closure and derivation sources for redistribution}"
  [[ "$SPECTRE_SUNFISH_REDISTRIBUTION_AUDITED" == 1 ]]
fi
system=$(readlink "$run/toplevel-result")
if [[ -L "$run/rootfs-recipe" ]]; then
  recipe=$(readlink "$run/rootfs-recipe")
else
  test -f "$run/image-ready"
  python3 "$port/scripts/verify-sunfish-generation.py" "$run"
  output=$(readlink "$run/rootfs-result")
  recipe=$("${query[@]}" --deriver "$output")
fi
[[ "$recipe" == /nix/store/*.drv ]] || { echo "Image derivation unavailable" >&2; exit 1; }

dependency_list="$work/inputs"
"${nix_cli[@]}" derivation show --recursive --store "$store" "$recipe" |
  jq -er --arg recipe "$recipe" '
    def storepath: "/nix/store/" + .;
    (.derivations // error("Expected versioned Nix derivation JSON")) as $graph |
    $graph[$recipe | split("/") | last] as $root |
    ($root.inputs.drvs | to_entries[]) as $input |
    $graph[$input.key] as $dep |
    $input.value.outputs[] as $name |
    [ ($input.key | storepath) + "^" + $name,
      ($dep.outputs[$name].path // error("Unresolved image input: " + $input.key + "^" + $name) | storepath) ] | @tsv
  ' > "$dependency_list"
mapfile -t inputs < <(cut -f2 "$dependency_list")
if [[ -L "$run/rootfs-recipe" ]]; then
  mapfile -t installables < <(cut -f1 "$dependency_list")
  extra=()
  bin=$(bash "$port/scripts/nix-cache.sh" bin)
  if [[ -n "$bin" ]]; then
    extra=(--option extra-substituters "$("$bin" url)" --option extra-trusted-public-keys "$("$bin" pubkey)")
  fi
  if [[ "$store" == /* ]]; then
    extra+=(--option build-users-group '')
  fi
  "${nix_cli[@]}" build --store "$store" --no-link "${extra[@]}" "${installables[@]}"
fi
realized_inputs=("$system" "${inputs[@]}")
for path in "${realized_inputs[@]}"; do
  "${query[@]}" --hash "$path" >/dev/null
done

# Keep the Mobile NixOS builder and its environment, with realized inputs as
# sources. Otherwise uploading the recipe also uploads its entire build graph.
# make_ext4fs preserves source mtimes, so normalize the files the builder added.
printf '%s\n' "${realized_inputs[@]}" > "$work/realized-inputs"
"${nix_cli[@]}" derivation show --store "$store" "$recipe" |
  jq -e --arg recipe "$recipe" --rawfile paths "$work/realized-inputs" '
    (.derivations[$recipe | split("/") | last] // error("Expected versioned Nix derivation JSON")) |
    .inputs.drvs = {} |
    .inputs.srcs = ((.inputs.srcs + ($paths | split("\n") | map(select(length > 0) | split("/") | last))) | unique) |
    .env.copyPhase = ("touch -h -d @1 -- ./nix ./nix/store ./nix-path-registration\n" + .env.copyPhase) |
    .outputs |= with_entries(.value = {}) |
    .env.out = "" | .env.metadata = ""
  ' > "$work/image-recipe.json"
recipe=$("${nix_cli[@]}" derivation add --store "$store" < "$work/image-recipe.json")
output=$("${nix_cli[@]}" derivation show --store "$store" "$recipe" |
  jq -er '.derivations | to_entries[0].value.outputs.out.path | "/nix/store/" + .')
roots=("$recipe" "$system")
for path in "${roots[@]}"; do
  "${query[@]}" --hash "$path" >/dev/null
done

# Take systemd-boot from the same Nix system closure. The cache release
# never needs a boot partition copied from a phone.
mapfile -t boot_packages < <("${query[@]}" --requisites "$system" | grep -E '^/nix/store/[^/]+-systemd-aarch64-unknown-linux-gnu-[0-9]')
loaders=()
for package in "${boot_packages[@]}"; do
  path="$package/lib/systemd/boot/efi/systemd-bootaa64.efi"
  if [[ "$store" == /* ]]; then
    path="$store$path"
  fi
  if [[ -s "$path" ]]; then
    loaders+=("$path")
  fi
done
if (( ${#loaders[@]} != 1 )); then
  echo "Expected exactly one ARM64 systemd-boot EFI file in the Sunfish system closure" >&2
  exit 1
fi
boot="$run/boot-cache"
mkdir -p "$boot"
install -m 0644 "${loaders[0]}" "$boot/BOOTAA64.EFI"
install -m 0644 "$run/boot/loader/entries/spectreos.conf" "$boot/"
install -m 0644 "$run/boot/spectreos/"{vmlinuz,initrd,sm7150-google-sunfish.dtb} "$boot/"
for name in BOOTAA64.EFI vmlinuz initrd sm7150-google-sunfish.dtb spectreos.conf; do
  digest=$(sha256sum < "$boot/$name")
  jq -n --arg name "$name" --arg digest "${digest%% *}" '{key:$name,value:$digest}' >> "$work/boot-hashes.jsonl"
done

if [[ "$local_firmware" == true ]]; then
  "${query[@]}" --requisites "${roots[@]}" > "$work/closure-requisites"
  if grep -Eq -- '-sunfish-(firmware-payload|early-firmware|firmware)(\.drv)?$|-(a615_zap|cdsp|modem)\.mbn$' "$work/closure-requisites"; then
    echo "The installer-firmware closure still references the legacy Sunfish payload" >&2
    exit 1
  fi
fi

case "$target" in
  "") cache="" ;;
  r2)
    bin=$(bash "$port/scripts/nix-cache.sh" bin)
    test -x "$bin"
    version=$(cat "$port/VERSION")
    fingerprint=$(printf '%s\n' "$recipe" "$system" | sha256sum | cut -c1-12)
    "$bin" push --store "$store" --app sunfish-image-inputs --version "$version-$fingerprint" \
      --arch aarch64-linux --pin --include-upstream "${roots[@]}"
    cache=$("$bin" url)
    ;;
  *)
    : "${SPECTRE_SUNFISH_TEST_SIGNING_KEY:?Specify a Nix secret key for the private test cache}"
    cache="file://$(realpath -m "$target")"
    "${nix_cli[@]}" copy --from "$store" --to "$cache?secret-key=$(realpath "$SPECTRE_SUNFISH_TEST_SIGNING_KEY")" "${roots[@]}"
    ;;
esac
jq -n --argjson local_firmware "$local_firmware" --arg system "$system" --arg recipe "$recipe" --arg output "$output" --arg cache "$cache" \
  --slurpfile boot "$work/boot-hashes.jsonl" \
  --args '$ARGS.positional | {schema: 1, product: "sunfish", local_firmware: $local_firmware, system: $system, recipe: $recipe, output: $output, cache: $cache, roots: ., boot_sha256: ($boot|from_entries)}' \
  "${roots[@]}" > "$manifest"
printf 'Cache plan: %s\nBoot files: %s\n' "$manifest" "$boot"
