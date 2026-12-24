#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
set -euo pipefail
cd "$(dirname "$0")"
j=$PWD
case "${1:-}" in
    --display|--sleep|--usb-high-observe|--usb-high|--usb-platform|--usb|--usb-reconnect) early=1 ;;
    --relocated-experimental) early=0 ;;
    ""|--early) early=1 ;;
    *) exit 2 ;;
esac
export early
r=$(realpath ../../../../..)
w=$r/dist/os/spectre-lab/fajita
out=$w/uboot61
rev=f8c04469e8284aa2f1691a30aa3b7dc59fa0b8cd
export CROSS_COMPILE=aarch64-linux-gnu- SOURCE_DATE_EPOCH=1797120000
mkdir -p "$out"
(cd "$w"; sha256sum --quiet -c SHA256SUMS)
python3 -B check_config.py "$w/kernel/.config"
"${PYTHON:-$r/dist/os/evidence/sunfish-20261212/venv/bin/python}" -B test_profile.py "$w/fajita.dtb"
if [[ ${1:-} == --display ]]; then
    bash display-image.sh --power
elif [[ ${1:-} == --sleep ]]; then
    bash display-image.sh --sleep
fi
tmp=$(mktemp -d "$out/build.XXXXXXXX")
cd "$tmp"
mkdir tree
key=$( { echo "$rev $early"; sha256sum "$j"/uboot-{image.sh,config.sh,ddr.patch,early.inc,chain.inc}; aarch64-linux-gnu-gcc -v 2>&1; } | sha256sum | cut -d' ' -f1)
cache=$out/objects.$key
warm=0
export build_src="$tmp/src"
if [[ $early == 1 && -f $cache/complete && ${CLEAN:-0} == 0 ]]; then
    if [[ $(stat -f -c %T /tmp) == tmpfs && $(df --output=avail -k /tmp | tail -1) -gt 1048576 && ${DISK_BUILD:-0} == 0 ]]; then
        scratch=$(mktemp -d /tmp/fajita-uboot.XXXXXXXX)
        trap 'python3 -c "import shutil,sys; shutil.rmtree(sys.argv[1])" "$scratch"' EXIT
        build_src="$scratch/src"
    fi
    cp -a "$cache/src" "$build_src"
    (cd "$build_src"; sha256sum --quiet -c "$cache/inputs")
    warm=1
else
mkdir src
git -C "$r/codes/u-boot" archive "$rev" | tar -xf - -C src
patch -s -d src -p1 < "$j/uboot-ddr.patch"
fi
export warm
. "$j/uboot-ramdisk.sh"
gzip -dc "$k/arch/arm64/boot/Image.gz" > Image
cmp Image "$k/arch/arm64/boot/Image"
cp "$k/arch/arm64/boot/Image.gz" packed
cat packed lab.gz > payload
test "$(stat -c %s payload)" -lt 12582912
if ((!warm)); then
cp "$j/uboot-early.inc" "$j/uboot-chain.inc" src/arch/arm/mach-snapdragon/
fi
python3 - <<'PY'
from pathlib import Path
import zlib, struct, os
d = Path(os.environ["build_src"]) / "arch/arm/mach-snapdragon"
if os.environ["warm"] == "0":
    board = d / "board.c"
    s = board.read_text()
    if os.environ["early"] == "1":
        sig = "int board_fdt_blob_setup(void **fdtp)"
        hook = "external_valid = external_fdt && !fdt_check_header(external_fdt);"
        assert s.count(sig) == s.count(hook) == 1
        s = s.replace(sig, '#include "uboot-early.inc"\n' + sig)
        s = s.replace(hook, hook + "\n\tif (external_valid)\n\t\tfajita_early(external_fdt);\n\thang();")
    a = s.index("int board_late_init(void)")
    b = s.index("static void build_mem_map(void)", a)
    board.write_text(s[:a] + '#include "uboot-chain.inc"\n\n' + s[b:])
image = Path("Image").read_bytes()
off, size, flags = struct.unpack_from("<QQQ", image, 8)
assert image[56:60] == b"ARM\x64" and off == 0 and flags & 8
assert len(image) <= size <= 32 << 20
with (d / "fajita-payload.h").open("w") as f:
    for label, blob in (("PACKED", Path("packed").read_bytes()), ("IMAGE", image), ("INITRD", Path("lab.gz").read_bytes())):
        print(f"#define LAB_{label} {len(blob)}U", file=f)
        print(f"#define LAB_{label}_CRC {zlib.crc32(blob)}U", file=f)
PY
cd "$build_src"
if ((!warm)); then bash "$j/uboot-config.sh"; fi
for key in PINCTRL_QCOM_SDM845 CLK_QCOM_SDM845 DM_PMIC DM_REGULATOR RNG_MSM QCOM_HYP_SMMU BOOTSTD USE_PREBOOT EFI_LOADER FASTBOOT BLK UFS MMC SCSI NVME MTD USB DFU CMD_SAVEENV REQUIRE_SERIAL_CONSOLE QCOM_GENI; do
 if grep -qx "CONFIG_$key=y" .config; then echo "Unexpected $key"; exit 1; fi
done
for key in GZIP AUTOBOOT CMD_RUN CMD_BOOTI ENV_IS_NOWHERE SUPPORT_RAW_INITRD BOARD_LATE_INIT OF_BOARD POSITION_INDEPENDENT; do
 grep -qx "CONFIG_$key=y" .config
done
grep -qx 'CONFIG_BOOTCOMMAND="run fajita_chain"' .config
grep -qx 'CONFIG_BOOTDELAY=-2' .config
make -s -j12 u-boot-nodtb.bin > "$tmp/build.log" 2>&1 || { tail -30 "$tmp/build.log"; exit 1; }
cd "$tmp"
if [[ $build_src != "$tmp/src" ]]; then
    mkdir src
    cp "$build_src"/{.config,u-boot,u-boot-nodtb.bin} src/
fi
if [[ $early == 1 && ! -e $cache ]]; then
    seed=$(mktemp -d "$out/seed.XXXXXXXX")
    cp -a src "$seed/src"
    (cd "$seed/src"; find . -type f -print0 | xargs -0 sha256sum > "$seed/inputs")
    touch "$seed/complete"
    mv -T "$seed" "$cache" || test -f "$cache/complete"
fi
echo "warm=$warm"
cp src/u-boot-nodtb.bin stage
args=()
if ((early)); then
    cp lab.gz payload
    echo 'console=tty0 rdinit=/init panic=12 loglevel=5 lab_stage=await-early-f8c04469' > cmdline
    if [[ ${1:-} == --usb-reconnect ]]; then
        sed -i 's/$/ lab_reconnect=1/' cmdline
    fi
    if [[ ${MEDIA_CHECK:-0} == 1 ]]; then
        grep -aqF 'titan_observe.ordered' Image
        if [[ ${TITAN_CONTROL:-0} != 1 ]]; then
            sed -i 's/$/ titan_observe.ordered=1/' cmdline
        fi
    fi
    args=(--cmdline "$(cat cmdline)")
    python3 "$j/uboot-early.py"
fi
gzip -nc stage > stage.gz-dtb
. "$j/uboot-profile.sh"
cat "$dtb" >> stage.gz-dtb
mkbootimg --header_version 1 --base 0 --pagesize 4096 --kernel stage.gz-dtb --ramdisk payload "${args[@]}" --output boot.img
test "$(stat -c %s boot.img)" -lt 67108864
unpack_bootimg --boot_img boot.img --out unpacked >header.log
cmp stage.gz-dtb unpacked/kernel
cmp payload unpacked/ramdisk
sha256sum boot.img stage src/.config src/u-boot-nodtb.bin Image lab.gz payload stage.gz-dtb > SHA256SUMS
sha256sum -c SHA256SUMS
echo "$tmp"
