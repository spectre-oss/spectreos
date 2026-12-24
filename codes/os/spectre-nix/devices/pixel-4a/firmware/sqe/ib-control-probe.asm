; SPDX-License-Identifier: MIT
; Host-only A618 QRisc probe for bounded IB1 control-register setup.
; Mesa's emulator does not execute IBs when these registers are written.
[016ee001]
mov $02, #reject
mov $rem, 0x80
cwrite $00, [$00 + @PACKET_TABLE_WRITE_ADDR]
(rep)cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x3f
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_ib
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x10
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_nop
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
waitin
mov $01, $data

check_ib:
brne $rem, 0x3, #reject
nop
mov $07, $data
mov $08, $data
mov $09, $data
and $0a, $07, 0x3
brne $0a, 0x0, #reject
nop
brne $08, 0x1, #reject
nop
breq $09, 0x0, #reject
nop
; This is a lab-only bound, not a production GPU-address policy.
sub $0a, $09, 0x1
ushr $0a, $0a, 0xc
brne $0a, 0x0, #reject
nop
; Require the whole buffer to fit [0x100006000, 0x10000a000).
sub $0a, $07, 0x6000
ushr $0c, $0a, 0xe
brne $0c, 0x0, #reject
nop
shl $0c, $09, 0x2
add $0a, $0a, $0c
sub $0a, $0a, 0x1
ushr $0a, $0a, 0xe
brne $0a, 0x0, #reject
nop
cread $0c, [$00 + @IB_LEVEL]
and $0c, $0c, 0x3
breq $0c, 0x0, #write_ib1
nop
breq $0c, 0x1, #write_ib2
nop
jump #reject
nop

write_ib1:
cwrite $07, [$00 + @IB1_BASE]
cwrite $08, [$00 + @IB1_BASE+0x1]
cwrite $09, [$00 + @IB1_DWORDS]
jump #ready
nop

write_ib2:
cwrite $07, [$00 + @IB2_BASE]
cwrite $08, [$00 + @IB2_BASE+0x1]
cwrite $09, [$00 + @IB2_DWORDS]

ready:
mov $06, 0x3
waitin
mov $01, $data

check_nop:
brne $rem, 0x1, #reject
nop
mov $04, $data
mov $06, 0x4
waitin
mov $01, $data

halt:
jump #halt
nop

reject:
mov $06, 0x2
jump #halt
nop
