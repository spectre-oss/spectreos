# SPDX-License-Identifier: GPL-2.0-only
set pagination off
set confirm off
hbreak hang
hbreak do_sync
set $entry=($loadaddr == 0x80000000 ? 0x80400000 : 0x80600000)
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
assert dt==0x82000000
for name,addr in [('lab.gz',0x83000000),('Image',entry)]:
 data=Path(name).read_bytes()
 for off in range(0,len(data),65536):
  chunk=data[off:off+65536]
  assert bytes(mem(addr+off,len(chunk)))==chunk
 print('verified',name)
n=int.from_bytes(mem(dt+4,4),'big')
assert 0<n<=0x200000
Path('handoff.dtb').write_bytes(bytes(mem(dt,n)))
end
