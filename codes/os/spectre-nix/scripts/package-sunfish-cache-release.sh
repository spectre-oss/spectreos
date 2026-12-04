#!/usr/bin/env bash
# Produce the signed manifest and boot assets consumed by the bundled installer.
set -euo pipefail

plan=${1:?Usage: package-sunfish-cache-release.sh PLAN BOOT_FILES SPARSE OUTPUT TAG}
boot=${2:?Specify verified Sunfish boot assets}
image=${3:?Specify the offline-assembled sparse reference image}
output=${4:?Specify a new output directory}
tag=${5:?Specify the release tag}
[[ "$tag" =~ ^sunfish-v[0-9]+\.[0-9]+\.[0-9]+-[a-f0-9]{12}$ ]]
jq -e '.product == "sunfish" and .schema == 1 and .cache == "https://cache.spectre.foo"' "$plan" >/dev/null
mkdir -- "$output"
assets="$output/boot-assets.jsonl"
for name in BOOTAA64.EFI spectreos.conf vmlinuz initrd sm7150-google-sunfish.dtb; do
  test -s "$boot/$name"
  cp -- "$boot/$name" "$output/$name"
  digest=$(sha256sum < "$output/$name")
  test "${digest%% *}" = "$(jq -er --arg name "$name" '.boot_sha256[$name]' "$plan")" || {
    echo "Boot asset $name does not match the staged Nix generation" >&2
    exit 1
  }
  jq -n --arg name "$name" --arg digest "${digest%% *}" --argjson size "$(stat -c %s "$output/$name")" \
    '{name:$name, sha256:$digest, size:$size}' >> "$assets"
done
digest=$(sha256sum < "$image")
working_space=${SUNFISH_WORKING_SPACE_BYTES:-25769803776}
uboot_json="null"
if [[ -n "${SUNFISH_UBOOT_IMAGE:-}" ]]; then
  test -s "$SUNFISH_UBOOT_IMAGE"
  python3 "$(dirname "$0")/../devices/pixel-4a/bootloader/package.py" verify "$SUNFISH_UBOOT_IMAGE" >/dev/null
  uboot_name="u-boot-sm7150-google-sunfish.img"
  cp -- "$SUNFISH_UBOOT_IMAGE" "$output/$uboot_name"
  uboot_digest=$(sha256sum < "$output/$uboot_name")
  uboot_json=$(jq -n --arg name "$uboot_name" --arg digest "${uboot_digest%% *}" \
    --argjson size "$(stat -c %s "$output/$uboot_name")" \
    '{name:$name, sha256:$digest, size:$size}')
fi
jq -n --arg tag "$tag" --slurpfile plan "$plan" --slurpfile boot "$assets" \
  --argjson uboot "$uboot_json" \
  --arg sha "${digest%% *}" --argjson size "$(stat -c %s "$image")" \
  --argjson space "$working_space" \
  '({schema:(if $plan[0].local_firmware then 3 else 2 end), product:"sunfish", tag:$tag, plan:$plan[0], boot:$boot, image_size:$size, image_sha256:$sha, working_space:$space} + (if $uboot != null then {uboot:$uboot} else {} end))' \
  > "$output/sunfish.json"
if [[ -n "${SUNFISH_RELEASE_SIGNING_KEY:-}" ]]; then
  openssl pkeyutl -sign -inkey "$SUNFISH_RELEASE_SIGNING_KEY" -rawin -in "$output/sunfish.json" -out "$output/sunfish.json.sig"
  test "$(stat -c %s "$output/sunfish.json.sig")" = 64
fi
rm -- "$assets"
