#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Build RAM-only interactive SpectreOS Lab UI image for Xiaomi Pocophone F1 (beryllium).
# Automatically removes Cargo intermediate target dir afterwards to save disk space.
set -euo pipefail
cd "$(dirname "$0")"
src=$(realpath ..)
out=$(realpath ../../../../../../dist/os/spectre-lab/beryllium)
uout="$out/ui"
cargo_dir="$out/ui-cargo"

cleanup() {
    rm -rf "$cargo_dir"
}
trap cleanup EXIT

python3 "$src/kernel/check_config.py" "$out/kernel/.config"
python3 "$src/kernel/check_dtb.py" --allow-slpi "$out/kernel/scripts/dtc/dtc" "$out/ui-slpi.dtb"
test -f "$out/kernel/arch/arm64/boot/Image.gz"

# Ensure static AArch64 hexagonrpcd is built
if [[ ! -x "$out/tools/hexagonrpcd" ]]; then
    bash ./build-hexagonrpcd.sh
fi

mkdir -p "$uout"
tmp=$(mktemp -d "$uout/build.XXXXXXXX")
trap 'rm -rf "$tmp" "$cargo_dir"' EXIT

# 1. Host unit tests & offline static AArch64 release build of libbhoo Lab UI
(
    cd "$src/ui"
    CARGO_TARGET_DIR="$cargo_dir" cargo test --offline --locked
    CARGO_TARGET_DIR="$cargo_dir" \
        CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
        CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C target-feature=+crt-static" \
        cargo build --offline --locked --release --target aarch64-unknown-linux-gnu
)

mkdir -p "$tmp/rd"/{bin,dev,sys,proc,tmp,run,etc,lib/firmware/qca,lib/firmware/qcom/sdm845/Xiaomi/beryllium,opt/qcom/dsp/sdsp}
aarch64-linux-gnu-strip -o "$tmp/rd/bin/lab-view" \
    "$cargo_dir/aarch64-unknown-linux-gnu/release/spectre-lab-ui"
cp "$src/../../../../utils/spectre-installer/web/fonts/Manrope-OFL.txt" "$tmp/rd/etc/"
cp "$out/tools/hexagonrpcd" "$tmp/rd/bin/hexagonrpcd"

# Bundle minimal WCN3990 BT firmware + signed regulatory.db (~130 KB total)
zstd -q -d -c /lib/firmware/qca/crbtfw21.tlv.zst > "$tmp/rd/lib/firmware/qca/crbtfw21.tlv"
zstd -q -d -c /lib/firmware/qca/crnv21.bin.zst > "$tmp/rd/lib/firmware/qca/crnv21.bin"
cp /lib/firmware/regulatory.db /lib/firmware/regulatory.db.p7s "$tmp/rd/lib/firmware/"

# Bundle SLPI sensor hub firmware, FastRPC shell, and sensor configs/registry (RAM-only)
fw_tar="$src/../../../spectre-nix/devices/poco-f1/firmware/beryllium.tar.gz"
fw_root=$(tar -tzf "$fw_tar" | awk -F/ 'NR==1{print $1}')
mkdir -p "$tmp/fw_extract"
tar -xzf "$fw_tar" -C "$tmp/fw_extract" \
    "$fw_root/lib/firmware/qcom/sdm845/Xiaomi/beryllium/slpi.mbn" \
    "$fw_root/lib/firmware/qcom/sdm845/Xiaomi/beryllium/slpir.jsn" \
    "$fw_root/lib/firmware/qcom/sdm845/Xiaomi/beryllium/slpius.jsn" \
    "$fw_root/usr/share/qcom/sdm845/Xiaomi/beryllium/dsp/sdsp/fastrpc_shell_2" \
    "$fw_root/usr/share/qcom/sdm845/Xiaomi/beryllium/sensors"
cp "$tmp/fw_extract/$fw_root/lib/firmware/qcom/sdm845/Xiaomi/beryllium/"{slpi.mbn,slpir.jsn,slpius.jsn} \
    "$tmp/rd/lib/firmware/qcom/sdm845/Xiaomi/beryllium/"
cp "$tmp/fw_extract/$fw_root/usr/share/qcom/sdm845/Xiaomi/beryllium/dsp/sdsp/fastrpc_shell_2" \
    "$tmp/rd/opt/qcom/dsp/sdsp/"
cp -r "$tmp/fw_extract/$fw_root/usr/share/qcom/sdm845/Xiaomi/beryllium/sensors" \
    "$tmp/rd/opt/qcom/"
rm -rf "$tmp/fw_extract"

# Optional signed gfdip TA blobs (never extracted from phone partitions automatically)
if [[ -f "$out/private/gfdip/gfdip.mdt" ]]; then
    cp "$out/private/gfdip/"gfdip.* "$tmp/rd/lib/firmware/"
fi

# 2. Static AArch64 PID 1, DRM/evdev presenter, and hardware test helpers (zero BusyBox/shell)
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    ui-init.c ../../../common/init/drm.c -o "$tmp/rd/init"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    ui-present.c -o "$tmp/rd/bin/ui-present"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    ir-capture.c -o "$tmp/rd/bin/ir-capture"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    bt-scan.c -o "$tmp/rd/bin/bt-scan"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    prox-probe.c -o "$tmp/rd/bin/prox-probe"
aarch64-linux-gnu-gcc -Os -Wall -Wextra -Werror -static -s \
    fp-probe.c -o "$tmp/rd/bin/fp-probe"

for bin in "$tmp/rd/init" "$tmp/rd/bin/ui-present" "$tmp/rd/bin/ir-capture" \
           "$tmp/rd/bin/bt-scan" "$tmp/rd/bin/prox-probe" "$tmp/rd/bin/fp-probe" \
           "$tmp/rd/bin/hexagonrpcd" "$tmp/rd/bin/lab-view"; do
    LC_ALL=C readelf -h "$bin" | grep -q 'Machine:.*AArch64'
    if readelf -l "$bin" | grep -q INTERP; then
        echo "ERROR: dynamically linked binary: $bin" >&2
        exit 1
    fi
done

# 3. Reproducible initramfs + Android boot v0 image
(
    cd "$tmp/rd"
    find . -exec touch -h -d @0 {} +
    find . -print0 | LC_ALL=C sort -z | cpio --null -o --quiet --reproducible -H newc --owner=0:0 | gzip -n -1 > "$tmp/ui.cpio.gz"
)

cat "$out/kernel/arch/arm64/boot/Image.gz" "$out/ui-slpi.dtb" > "$tmp/Image.gz-dtb"
cmdline='console=tty0 rdinit=/init panic=12 loglevel=4 ui_lab=1'
mkbootimg --header_version 0 --base 0 --pagesize 4096 --second_offset 0x00f00000 \
    --kernel "$tmp/Image.gz-dtb" --ramdisk "$tmp/ui.cpio.gz" --cmdline "$cmdline" \
    --output "$tmp/ui-boot.img"

size=$(stat -c %s "$tmp/ui-boot.img")
test "$size" -lt 67108864

unpack_bootimg --boot_img "$tmp/ui-boot.img" --out "$tmp/unpacked" >/dev/null
cmp "$tmp/Image.gz-dtb" "$tmp/unpacked/kernel"
cmp "$tmp/ui.cpio.gz" "$tmp/unpacked/ramdisk"

mv "$tmp/ui.cpio.gz" "$uout/ui.cpio.gz"
mv "$tmp/ui-boot.img" "$uout/ui-boot.img"
(
    cd "$uout"
    sha256sum ui-boot.img ui.cpio.gz > SHA256SUMS
    sha256sum -c SHA256SUMS
)
echo "PASS Beryllium Lab UI image ($size bytes, sha256=$(sha256sum "$uout/ui-boot.img" | awk '{print $1}'))"
