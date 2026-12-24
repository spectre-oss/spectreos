#!/usr/bin/env bash
# Extract Pixel 4a (sunfish) firmware blobs from PIXEL_4A_ROOT (default: context/pixel-4a)
# into a clean local staging directory consumed by devices/pixel-4a/device.nix.
set -euo pipefail

dest=${1:?Usage: stage-pixel4a-firmware.sh <dest-dir>}
if [[ "${SPECTRE_PUBLIC_RELEASE:-0}" == 1 ]]; then
  echo "Public builds cannot use the private Pixel 4a firmware extractor or reuse its staged output" >&2
  exit 1
fi
pixel=${PIXEL_4A_ROOT:?Set PIXEL_4A_ROOT to the Pixel 4a workspace (e.g. context/pixel-4a)}
fingerprint_parts=(mdt b00 b01 b02 b03 b04 b05 b06 b07)

has_fingerprint_payload() {
  local part
  for part in "${fingerprint_parts[@]}"; do
    [[ -s "$dest/qcom/sunfish/fpctzappfingerprint.$part" ]] || return 1
  done
}

# Skip re-extraction if already complete (and all .zst blobs decompressed so
# NixOS compressFirmware never produces unreadable .zst.zst files).
if [[ -s "$dest/qcom/a630_gmu.bin" && -s "$dest/qcom/a630_sqe.fw" && \
      -s "$dest/qcom/sm7150/google/sunfish/cdsp.mbn" && \
      -s "$dest/qcom/sm7150/google/sunfish/a615_zap.mbn" && \
      -s "$dest/ath10k/WCN3990/hw1.0/board-2.bin" && \
      -s "$dest/ath10k/WCN3990/hw1.0/firmware-5.bin" && \
      -s "$dest/qca/crbtfw21.tlv" ]] && has_fingerprint_payload && \
   [[ ! -e "$dest/regulatory.db" && ! -e "$dest/regulatory.db.p7s" ]] && \
   [[ -z "$(find "$dest" -name '*.zst' -print -quit 2>/dev/null)" ]]; then
  python3 "$(dirname "$0")/../devices/pixel-4a/firmware/check-staged-inventory.py" \
    "$dest" --current-stage
  echo "Pixel 4a firmware already staged at $dest"
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

tar -xzf "$pixel/phone-info/linux-before-fingerprint-2026-09-07/rootfs.tar.gz" \
  -C "$tmp" --wildcards \
  './usr/lib/firmware/qcom/sm7150/google/sunfish/*' \
  './usr/lib/firmware/qcom/a630_*' \
  './usr/lib/firmware/ath10k/WCN3990/*' \
  './usr/lib/firmware/qca/crbtfw*.tlv*' \
  './usr/lib/firmware/qca/crnv*.bin*'

fw="$tmp/usr/lib/firmware"
mkdir -p "$fw/qcom/sunfish"
vendor="$pixel/files/original-rom/unpacked/vendor.img"
for part in "${fingerprint_parts[@]}"; do
  name="fpctzappfingerprint.$part"
  debugfs -R "dump /firmware/$name $fw/qcom/sunfish/$name" "$vendor" >/dev/null
  test -s "$fw/qcom/sunfish/$name"
done

# Decompress all .zst blobs (ath10k/WCN3990, qca/crbtfw*, qcom/a630_*) so
# NixOS's firmware compression does not double-compress them into .zst.zst.
find "$fw" -name '*.zst' -exec zstd -d --rm {} +
test -s "$fw/qcom/a630_sqe.fw"
test -s "$fw/qcom/a630_gmu.bin"
test -s "$fw/qcom/sm7150/google/sunfish/cdsp.mbn"
test -s "$fw/qcom/sm7150/google/sunfish/a615_zap.mbn"
test -s "$fw/ath10k/WCN3990/hw1.0/board-2.bin"
test -s "$fw/ath10k/WCN3990/hw1.0/firmware-5.bin"
test -s "$fw/qca/crbtfw21.tlv"

# Keep the private stage limited to the reviewed filename inventory.
python3 "$(dirname "$0")/../devices/pixel-4a/firmware/check-staged-inventory.py" \
  "$fw" --current-stage

rm -rf "$dest"
mkdir -p "$(dirname "$dest")"
mv "$fw" "$dest"
echo "Staged Pixel 4a firmware at $dest"
