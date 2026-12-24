; SPDX-License-Identifier: MIT
; Bounded A618 QRisc dispatch probe for the public Android KGSL packet shape.
; CP_WHERE_AM_I writes its caller-supplied GPU shadow pointer only.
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
breq $rem, 0x1, #read_nop_one
nop
breq $rem, 0x2, #read_nop_two
nop
jump #reject
nop

read_nop_one:
mov $04, $data
mov $06, 0x1
waitin
mov $01, $data

read_nop_two:
mov $04, $data
mov $05, $data
xor $04, $04, $05
mov $06, 0x1
waitin
mov $01, $data

reject:
mov $06, 0x2
halt:
jump #halt
nop

check_whereami:
brne $rem, 0x2, #reject
nop
brne $0b, 0x1, #reject
nop
; KGSL supplies a 64-bit shadow IOVA. Copy the control register's read
; pointer to that address through the documented NRT pipe registers.
mov $07, $data
mov $0c, $data
cread $0d, [$00 + 0x001]
mov $addr, 0x00a0 << 24
mov $data, $07
mov $data, $0c
mov $addr, 0xa204 << 16
mov $data, $0d
mov $06, 0x5
waitin
mov $01, $data

check_init:
brne $rem, 0xb, #reject
nop
brne $0b, 0x0, #reject
nop
mov $09, $data
mov $0a, 0x16f
xor $09, $09, $0a
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x3, #reject
nop
mov $09, $data
mov $0a, 0x2000 << 16
xor $09, $09, $0a
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x2, #reject
nop
; The GPL driver supplies a dynamic register-list GPU address here.
mov $08, $data
mov $09, $data
mov $0a, $data
brne $0a, 0x0, #reject
nop
mov $0a, $data
brne $0a, 0x0, #reject
nop
; Read only the 16-byte cpu_gpu_lock header and the first register pair.
; KGSL allocates the list as a page; no register from it is written yet.
breq $08, 0x0, #reject
nop
and $0a, $08, 0x0003
brne $0a, 0x0, #reject
nop
cwrite $08, [$00 + 0x018]
cwrite $09, [$00 + 0x019]
mov $0a, 0x6
cwrite $0a, [$00 + 0x01a]
mov $03, $memdata
brne $03, 0x0, #reject
nop
mov $03, $memdata
brne $03, 0x0, #reject
nop
mov $03, $memdata
brne $03, 0x0, #reject
nop
mov $0e, $memdata
; cpu_gpu_lock packs two 16-bit dword counts. KGSL allocates one page:
; the 16-byte header leaves at most 1020 dwords for register pairs.
and $03, $0e, 0xffff
breq $03, 0x0, #reject
nop
and $0a, $03, 0x1
brne $0a, 0x0, #reject
nop
min $0a, $03, 0x3fc
xor $0a, $0a, $03
brne $0a, 0x0, #reject
nop
ushr $0f, $0e, 0x10
and $0a, $0f, 0x1
brne $0a, 0x0, #reject
nop
min $0a, $03, $0f
xor $0a, $0a, $0f
brne $0a, 0x0, #reject
nop
mov $05, $memdata
mov $0a, $memdata
mov $0b, 0x1
mov $06, 0x4
waitin
mov $01, $data
