; SPDX-License-Identifier: MIT
; Host-only A618 QRisc lab: apply bounded KGSL register pairs under lock.
; This experimental list traversal is not a Pixel-validated SQE program.
[016ee001]
mov $0b, 0
mov $02, #reject
mov $rem, 0x80
cwrite $00, [$00 + @PACKET_TABLE_WRITE_ADDR]
(rep)cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x10
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_nop
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x48
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_init
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x62
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_whereami
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
waitin
mov $01, $data

check_nop:
breq $rem, 1, #read_nop_one
nop
breq $rem, 2, #read_nop_two
nop
jump #reject
nop

read_nop_one:
mov $04, $data
mov $06, 1
waitin
mov $01, $data

read_nop_two:
mov $04, $data
mov $05, $data
xor $04, $04, $05
mov $06, 1
waitin
mov $01, $data

check_whereami:
brne $rem, 2, #reject
nop
brne $0b, 1, #reject
nop
mov $07, $data
mov $0c, $data
cread $0d, [$00 + 0x001]
mov $addr, 0x00a0 << 24
mov $data, $07
mov $data, $0c
mov $addr, 0xa204 << 16
mov $data, $0d
mov $06, 5
waitin
mov $01, $data

reject:
mov $06, 0x2
halt:
jump #halt
nop

timeout:
mov $06, 0x3
jump #halt
nop

; Release our flag on every path after the first lock write.
release:
mov $addr, 0x00a0 << 24
mov $data, $08
mov $data, $09
mov $addr, 0xa204 << 16
mov $data, 0x0
ret
nop

reject_locked:
call #release
nop
jump #reject
nop

timeout_locked:
call #release
nop
jump #timeout
nop

check_init:
brne $rem, 0xb, #reject
nop
brne $0b, 0, #reject
nop
mov $0a, $data
mov $0b, 0x16f
xor $0a, $0a, $0b
brne $0a, 0, #reject
nop
mov $0a, $data
brne $0a, 3, #reject
nop
mov $0a, $data
mov $0b, 0x2000 << 16
xor $0a, $0a, $0b
brne $0a, 0, #reject
nop
mov $0a, $data
brne $0a, 0, #reject
nop
mov $0a, $data
brne $0a, 0, #reject
nop
mov $0a, $data
brne $0a, 0, #reject
nop
mov $0a, $data
brne $0a, 2, #reject
nop
mov $08, $data
mov $09, $data
mov $0a, $data
brne $0a, 0, #reject
nop
mov $0a, $data
brne $0a, 0, #reject
nop
breq $08, 0, #reject
nop
and $0a, $08, 3
brne $0a, 0, #reject
nop

; Peterson side 1: flag_ucode=1, then turn=1.
mov $addr, 0x00a0 << 24
mov $data, $08
mov $data, $09
mov $addr, 0xa204 << 16
mov $data, 1
add $0c, $08, 8
addhi $0d, $09, 0
mov $addr, 0x00a0 << 24
mov $data, $0c
mov $data, $0d
mov $addr, 0xa204 << 16
mov $data, 1
mov $07, 0x40

retry:
cwrite $08, [$00 + @MEM_READ_ADDR]
cwrite $09, [$00 + @MEM_READ_ADDR+0x1]
mov $0a, 4
cwrite $0a, [$00 + @MEM_READ_DWORDS]
mov $03, $memdata
brne $03, 1, #reject_locked
nop
mov $04, $memdata
mov $05, $memdata
mov $0e, $memdata
breq $04, 0, #acquired
nop
brne $05, 1, #acquired
nop
sub $07, $07, 1
breq $07, 0, #timeout_locked
nop
jump #retry
nop

acquired:
; Check the mutable header after winning the lock. One page leaves
; 1020 dwords; pairs and the static/dynamic boundary must be even.
and $03, $0e, 0xffff
breq $03, 0, #reject_locked
nop
and $0a, $03, 1
brne $0a, 0, #reject_locked
nop
min $0a, $03, 0x3fc
xor $0a, $0a, $03
brne $0a, 0, #reject_locked
nop
ushr $0f, $0e, 0x10
and $0a, $0f, 1
brne $0a, 0, #reject_locked
nop
min $0a, $03, $0f
xor $0a, $0a, $0f
brne $0a, 0, #reject_locked
nop

add $0c, $08, 0x10
addhi $0d, $09, 0
cwrite $0c, [$00 + @MEM_READ_ADDR]
cwrite $0d, [$00 + @MEM_READ_ADDR+0x1]
cwrite $03, [$00 + @MEM_READ_DWORDS]
ushr $07, $03, 1

apply_pair:
mov $0c, $memdata
mov $0d, $memdata
cwrite $0c, [$00 + @REG_WRITE_ADDR]
cwrite $0d, [$00 + @REG_WRITE]
sub $07, $07, 1
brne $07, 0, #apply_pair
nop
call #release
nop
mov $0b, 1
mov $06, 4
waitin
mov $01, $data
