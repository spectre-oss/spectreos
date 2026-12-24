#!/bin/bash
# SPDX-License-Identifier: GPL-2.0-only
# Synthetic ABL input. No USB interface or host disk attached to QEMU.
set -euo pipefail
umask 077
J=$(realpath "$(dirname "$0")")
R=$(realpath "$J/../../../../..")
W=$R/dist/os/spectre-lab/fajita
[[ $1 =~ ^build\.[a-zA-Z0-9]+$ ]]
V=$R/dist/os/evidence/sunfish-20261212/continuation/virt79
cd "$W/uboot61/$1"
sha256sum --quiet -c SHA256SUMS
stage=src/u-boot-nodtb.bin
addr=0x80080000
trace=uboot-entry.gdb
if [[ -f cmdline ]]; then
    stage=stage
    addr=${2:-0x80000000}
    [[ $addr == 0x80000000 || $addr == 0x80080000 ]]
    trace=uboot-early.gdb
fi
sed "s/0x80080000/$addr/" "$J/uboot-el1.S" | aarch64-linux-gnu-as -o enter.o
aarch64-linux-gnu-objcopy -O binary enter.o enter.bin
P=$R/dist/os/evidence/sunfish-20261212/venv/bin/python
"$P" - "$W" <<'PY'
from pathlib import Path
import libfdt,sys,struct
import zlib
reader = zlib.decompressobj(16 + zlib.MAX_WBITS)
if reader.decompress(Path('stage.gz-dtb').read_bytes()) != Path('stage').read_bytes() or not reader.eof:
    raise SystemExit("Packaged stage mismatch")
dt = libfdt.Fdt(reader.unused_data)
dt.resize(dt.totalsize()+8192)
if Path("cmdline").exists():
 dt.setprop_str(dt.path_offset('/chosen'),'bootargs',Path('cmdline').read_text().strip())
dt.setprop(dt.path_offset('/memory'),'reg',struct.pack('>QQ',0x80000000,0x1fc8a0000))
for s,x in [('start',0x83000000),('end',0x83000000+Path('payload').stat().st_size)]:
 dt.setprop_u64(dt.path_offset('/chosen'),'linux,initrd-'+s,x)
Path('sim.dtb').write_bytes(dt.as_bytearray())
PY
sock=$PWD/gdb.sock
LD_LIBRARY_PATH="$V/usr/lib" "$V/usr/bin/qemu-system-aarch64" -M virt,virtualization=on,gic-version=3 -cpu max -m 10G -nodefaults -nic none -display none -S -gdb unix:"$sock",server=on,wait=off -device loader,file="$stage",addr="$addr",force-raw=on -device loader,file=enter.bin,addr=0x41000000,force-raw=on,cpu-num=0 -device loader,file=sim.dtb,addr=0x82000000,force-raw=on -device loader,file=payload,addr=0x83000000,force-raw=on -no-reboot >sim.log 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
sleep .35
cat sim.log
timeout 32 gdb -nx -q -batch -ex 'set architecture aarch64' -ex 'set auto-load off' -ex 'set debuginfod enabled off' -ex "add-symbol-file src/u-boot -o $addr" -ex "target remote $sock" -ex 'set $x0=0x82000000' -ex "set \$loadaddr=$addr" -x "$J/$trace"
"$P" -B "$J/check.py" handoff.dtb
"$P" - <<'PY'
from pathlib import Path
import libfdt
dt = libfdt.Fdt(Path('handoff.dtb').read_bytes())
original = libfdt.Fdt(Path('sim.dtb').read_bytes())
assert dt.getprop(dt.path_offset('/memory'), 'reg') == original.getprop(original.path_offset('/memory'), 'reg')
node = dt.path_offset('/chosen')
args = dt.getprop(node, 'bootargs').as_str().split()
if Path('cmdline').exists():
    assert 'lab_stage=uboot-early-f8c04469' in args
    assert dt.getprop(node, 'linux,initrd-start').as_uint64() == 0x83000000
    assert dt.getprop(node, 'linux,initrd-end').as_uint64() == 0x83000000 + Path('lab.gz').stat().st_size
    print("PASS early EL1 handoff")
    raise SystemExit
assert 'lab_stage=uboot-f8c04469' in args
mapping, = [a for a in args if a.startswith('lab_map=')]
kernel, ramdisk, tree = [int(x, 16) for x in mapping[8:].split(',')]
assert kernel % (2 << 20) == 0
assert ramdisk == kernel + (32 << 20) and tree == kernel + (48 << 20)
assert dt.getprop(node, 'linux,initrd-start').as_uint64() == ramdisk
assert dt.getprop(node, 'linux,initrd-end').as_uint64() == ramdisk + Path('lab.gz').stat().st_size
print('PASS synthetic EL1 handoff', mapping)
PY
