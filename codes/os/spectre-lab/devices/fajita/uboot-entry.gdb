# SPDX-License-Identifier: GPL-2.0-only
set pagination off
set confirm off
set print frame-arguments none
hbreak relocate_code
continue
delete
eval "symbol-file -o 0x%lx src/u-boot", $x0
hbreak panic
hbreak hang
hbreak do_sync
hbreak cli_loop
hbreak do_booti


continue
x/s argv[1]
x/s argv[2]
x/s argv[3]
set $entry=(long)0
python
gdb.execute("set $entry=0x"+gdb.parse_and_eval('argv[1]').string())
end
hbreak *$entry
continue
info reg pc x0 x1 x2 x3

python
from pathlib import Path
assert int(gdb.parse_and_eval('$pc'))==int(gdb.parse_and_eval('$entry'))
assert all(int(gdb.parse_and_eval('$x%d'%i))==0 for i in [1,2,3])
mem=gdb.selected_inferior().read_memory
dt=int(gdb.parse_and_eval('$x0'))
entry=int(gdb.parse_and_eval('$pc'))
assert dt==entry+0x3000000
for name,addr in [('lab.gz',entry+0x2000000),('Image',entry)]:
 data=Path(name).read_bytes()
 for off in range(0,len(data),65536):
  chunk=data[off:off+65536]
  assert bytes(mem(addr+off,len(chunk)))==chunk
 print('verified',name)
n=int.from_bytes(mem(dt+4,4),'big')
assert 0<n<=0x200000
Path('handoff.dtb').write_bytes(bytes(mem(dt,n)))
end
