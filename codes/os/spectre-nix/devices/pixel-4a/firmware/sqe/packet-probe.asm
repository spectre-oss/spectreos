; SPDX-License-Identifier: MIT
; Emulator-only A6xx packet dispatch, with a sixteen-byte scratch aperture.
[016ee001]
mov $02, #reject
mov $rem, 0x80
cwrite $00, [$00 + @PACKET_TABLE_WRITE_ADDR]
(rep)cwrite $02, [$00 + @PACKET_TABLE_WRITE]

; Install CP_NOP (0x10) and the bounded CP_MEM_WRITE (0x3d).
mov $02, 0x10
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_nop
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x3d
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_write
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x48
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_init
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x46
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_event
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
waitin
mov $01, $data

check_nop:
breq $rem, 0x2, #read_nop
nop
jump #reject
nop

read_nop:
mov $04, $data
mov $05, $data
xor $04, $04, $05
mov $06, 0x1
waitin
mov $01, $data

check_write:
mov $0c, 0x3
; Two address words followed by one or two data words.
breq $rem, 0x3, #check_address
nop
breq $rem, 0x4, #check_address
nop
jump #reject
nop

check_init:
; The public Linux A6xx driver submits this eight-word startup packet.
brne $rem, 0x8, #reject
nop
brne $0b, 0x0, #reject
nop
mov $09, $data
sub $09, $09, 0x2f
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
mov $09, 0x0
(rep)or $09, $09, $data
brne $09, 0x0, #reject
nop
mov $0b, 0x1
mov $06, 0x4
waitin
mov $01, $data

check_event:
; Model only the completion write for a Linux CACHE_FLUSH_TS request.
brne $0b, 0x1, #reject
nop
brne $rem, 0x4, #reject
nop
mov $09, $data
mov $0a, 0x8000 << 16
or $0a, $0a, 0x4
xor $09, $09, $0a
brne $09, 0x0, #reject
nop
mov $0c, 0x5

check_address:
mov $08, $data
mov $09, $data
brne $09, 0x0, #reject
nop
ushr $0a, $08, 0x4
sub $0a, $0a, 0x500
brne $0a, 0x0, #reject
nop
and $0a, $08, 0x3
brne $0a, 0x0, #reject
nop
breq $rem, 0x1, #write_scratch
nop
; A second word at the final aligned address would leave the aperture.
and $0a, $08, 0xf
breq $0a, 0xc, #reject
nop

write_scratch:
; NRT_ADDR is a 64-bit pipe register; NRT_DATA advances it by a word.
mov $addr, 0xa0 << 24
mov $data, $08
mov $data, $09
mov $addr, 0xa204 << 16
mov $data, $data
breq $rem, 0x0, #write_done
nop
mov $data, $data

write_done:
mov $06, $0c
waitin
mov $01, $data

reject:
mov $06, 0x2
halt:
jump #halt
nop
