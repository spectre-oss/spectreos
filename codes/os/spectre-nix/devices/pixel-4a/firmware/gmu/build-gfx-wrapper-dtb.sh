#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Build a separate, opt-in Sunfish GPU wrapper DTB from the current kernel.
set -euo pipefail

kernel=$(realpath "${1:?kernel source directory required}")
build=$(realpath "${2:?Pixel kernel build directory required}")
output=${3:?experimental output DTB required}
source_dir="$kernel/arch/arm64/boot/dts/qcom"
dtc="$build/obj/scripts/dtc/dtc"
fdtoverlay="$build/obj/scripts/dtc/fdtoverlay"
normal="$build/out/sm7150-google-sunfish.dtb"
config="$build/out/config"
vmlinux="$build/obj/vmlinux"
clang=${CLANG:-/usr/lib/llvm22/bin/clang}

for path in "$dtc" "$fdtoverlay" "$normal" "$config" "$vmlinux" "$clang" \
    "$source_dir/sm7150-google-sunfish.dts" \
    "$source_dir/sm7150-google-sunfish-gfx-wrapper.dtso"; do
    test -s "$path" || { echo "Missing input: $path" >&2; exit 1; }
done
grep -qx 'CONFIG_SM_GPUCC_7150_GFX=y' "$config" || {
    echo "Pixel kernel lacks CONFIG_SM_GPUCC_7150_GFX=y" >&2
    exit 1
}
LC_ALL=C grep -aFq 'qcom,sm7150-gpucc-gfx-wrapper' "$vmlinux" || {
    echo "Pixel kernel lacks the SM7150 GPUCC device match" >&2
    exit 1
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cpp_flags=(-E -nostdinc -I "$kernel/scripts/dtc/include-prefixes"
    -undef -D__DTS__ -x assembler-with-cpp)
dtc_flags=(-I dts -O dtb -b 0 -i "$source_dir"
    -i "$kernel/scripts/dtc/include-prefixes"
    -Wno-unique_unit_address -Wno-unit_address_vs_reg
    -Wno-avoid_unnecessary_addr_size -Wno-alias_paths
    -Wno-interrupt_map -Wno-simple_bus_reg)

"$clang" "${cpp_flags[@]}" "$source_dir/sm7150-google-sunfish.dts" \
    -o "$tmp/base.dts"
"$dtc" "${dtc_flags[@]}" -o "$tmp/base.dtb" "$tmp/base.dts"
cmp "$tmp/base.dtb" "$normal"

"$clang" "${cpp_flags[@]}" \
    "$source_dir/sm7150-google-sunfish-gfx-wrapper.dtso" -o "$tmp/gfx.dts"
"$dtc" -@ "${dtc_flags[@]}" -o "$tmp/base-symbols.dtb" "$tmp/base.dts"
"$dtc" -@ "${dtc_flags[@]}" -o "$tmp/gfx.dtbo" "$tmp/gfx.dts"
"$fdtoverlay" -i "$tmp/base-symbols.dtb" -o "$tmp/merged.dtb" "$tmp/gfx.dtbo"
"$dtc" -I dtb -O dts -Wno-unique_unit_address \
    -Wno-unit_address_vs_reg -Wno-avoid_unnecessary_addr_size \
    -Wno-alias_paths -Wno-interrupt_map -Wno-simple_bus_reg \
    -o "$tmp/merged.dts" "$tmp/merged.dtb"
"$dtc" -I dtb -O dts -Wno-unique_unit_address \
    -Wno-unit_address_vs_reg -Wno-avoid_unnecessary_addr_size \
    -Wno-alias_paths -Wno-interrupt_map -Wno-simple_bus_reg \
    -o "$tmp/normal.dts" "$normal"

python3 - "$tmp/normal.dts" "$tmp/merged.dts" <<'PY'
import pathlib
import re
import sys

normal_text = pathlib.Path(sys.argv[1]).read_text()
text = pathlib.Path(sys.argv[2]).read_text()

def node(source, label):
    match = re.search(r'\b' + re.escape(label) + r': [^{]+\{(.*?)\n\s*\};',
                      source, re.S)
    if not match:
        raise SystemExit(f'missing merged node: {label}')
    return match.group(1)

def phandle(body):
    match = re.search(r'\bphandle = <(0x[0-9a-f]+)>;', body)
    if not match:
        raise SystemExit('missing merged phandle')
    return match.group(1)

normal_match = re.search(r'\bclock-controller@5090000\s*\{(.*?)\n\s*\};',
                         normal_text, re.S)
if not normal_match:
    raise SystemExit('missing normal GPUCC node')
normal_gpucc = normal_match.group(1)
if ('compatible = "qcom,sm7150-gpucc", "qcom,sc7180-gpucc";'
        not in normal_gpucc or 'power-domains =' in normal_gpucc):
    raise SystemExit('normal GPUCC no longer uses the SC7180 fallback topology')

gpu = node(text, 'gpu')
gpucc = node(text, 'gpucc')
gmu = node(text, 'gmu')
rpmhpd = node(text, 'rpmhpd')
clock_id = phandle(gpucc)
power_id = phandle(rpmhpd)
required = [
    ('GPU GFX3D clock', f'clocks = <{clock_id} 0x0b>;', gpu),
    ('GPU GFX domain', f'power-domains = <{power_id} 0x03>;', gpu),
    ('GPUCC CX/GFX domains',
     f'power-domains = <{power_id} 0x00 {power_id} 0x03>;', gpucc),
    ('GPUCC domain names', 'power-domain-names = "cx", "gfx";', gpucc),
    ('GPUCC experimental compatible',
     'compatible = "qcom,sm7150-gpucc-gfx-wrapper";', gpucc),
    ('GMU wrapper', 'compatible = "qcom,adreno-gmu-wrapper";', gmu),
    ('GMU CX/GX domains',
     f'power-domains = <{clock_id} 0x00 {clock_id} 0x01>;', gmu),
    ('GMU domain names', 'power-domain-names = "cx", "gx";', gmu),
]
for name, value, body in required:
    if value not in body:
        raise SystemExit(f'missing merged property: {name}')
print('normal GPUCC fallback and merged GPU wrapper links verified')
PY

mkdir -p "$(dirname "$output")"
install -m 644 "$tmp/merged.dtb" "$output"
sha256sum "$output"
