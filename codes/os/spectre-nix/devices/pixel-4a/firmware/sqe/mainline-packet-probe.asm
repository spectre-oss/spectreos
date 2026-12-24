; SPDX-License-Identifier: MIT
; Bounded A618 QRisc dispatcher for the public mainline DRM/MSM init shape.
; CP_WHERE_AM_I writes its caller-supplied GPU shadow pointer only.
[016ee001]
mov $0b, 0
mov $02, #reject
mov $rem, 0x80
cwrite $00, [$00 + @PACKET_TABLE_WRITE_ADDR]
(rep)cwrite $02, [$00 + @PACKET_TABLE_WRITE]

mov $02, 0x04
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_scratch_pkt4
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x10
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_nop
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x48
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_init
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x3d
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_mem_write
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x3c
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_wait_reg_mem
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x3e
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_reg_to_mem
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
mov $02, 0x62
cwrite $02, [$00 + @PACKET_TABLE_WRITE_ADDR]
mov $02, #check_whereami
cwrite $02, [$00 + @PACKET_TABLE_WRITE]
waitin
mov $01, $data

check_scratch_pkt4:
brne $0b, 0x1, #reject
nop
brne $rem, 0x1, #reject
nop
mov $09, 0x0808 << 16
or $09, $09, 0x8501
xor $0a, $09, $01
breq $0a, 0x0, #write_scratch_pkt4
nop
mov $09, 0x0005 << 16
or $09, $09, 0x0e01
xor $09, $09, $01
brne $09, 0x0, #reject
nop
mov $0c, $data
brne $0c, 0x1, #reject
nop
mov $09, 0x50e
cwrite $09, [$00 + @REG_WRITE_ADDR]
cwrite $0c, [$00 + @REG_WRITE]
mov $06, 0xa
waitin
mov $01, $data

write_scratch_pkt4:
nop
mov $0c, $data
mov $09, 0x885
cwrite $09, [$00 + @REG_WRITE_ADDR]
cwrite $0c, [$00 + @REG_WRITE]
mov $06, 0x8
waitin
mov $01, $data

check_reg_to_mem:
brne $0b, 0x1, #reject
nop
brne $rem, 0x3, #reject
nop
mov $07, $data
mov $09, 0x4008 << 16
or $0a, $09, 0x400
xor $0a, $07, $0a
breq $0a, 0x0, #read_cp_counter
nop
or $0a, $09, 0x982
xor $0a, $07, $0a
breq $0a, 0x0, #read_context_counter
nop
jump #reject
nop

read_cp_counter:
mov $07, 0x400
jump #read_counter
nop

read_context_counter:
mov $07, 0x982
jump #read_counter
nop

read_counter:
mov $08, $data
mov $0c, $data
cwrite $07, [$00 + @REG_READ_ADDR]
mov $09, 0x2
cwrite $09, [$00 + @REG_READ_DWORDS]
mov $09, $regdata
mov $0a, $regdata
mov $addr, 0x00a0 << 24
mov $data, $08
mov $data, $0c
mov $addr, 0xa204 << 16
mov $data, $09
mov $data, $0a
mov $06, 0x7
waitin
mov $01, $data

check_mem_write:
brne $0b, 0x1, #reject
nop
breq $rem, 0x3, #write_one
nop
breq $rem, 0x5, #write_three
nop
jump #reject
nop

write_one:
mov $07, $data
mov $08, $data
mov $09, $data
mov $addr, 0x00a0 << 24
mov $data, $07
mov $data, $08
mov $addr, 0xa204 << 16
mov $data, $09
mov $06, 0x6
waitin
mov $01, $data

check_wait_reg_mem:
brne $0b, 0x1, #reject
nop
brne $rem, 0x6, #reject
nop
mov $09, $data
brne $09, 0x3, #reject
nop
mov $09, $data
mov $0a, 0x50f
xor $09, $09, $0a
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x1, #reject
nop
mov $09, $data
brne $09, 0x1, #reject
nop
mov $09, $data
brne $09, 0x0, #reject
nop
mov $0c, 0x40

wait_sram_ready:
mov $09, 0x50f
cwrite $09, [$00 + @REG_READ_ADDR]
mov $09, 0x1
cwrite $09, [$00 + @REG_READ_DWORDS]
mov $09, $regdata
and $09, $09, 0x1
breq $09, 0x1, #wait_sram_done
nop
sub $0c, $0c, 0x1
brne $0c, 0x0, #wait_sram_ready
nop
jump #reject
nop

wait_sram_done:
mov $06, 0x9
waitin
mov $01, $data

write_three:
mov $07, $data
mov $08, $data
mov $09, $data
mov $0a, $data
mov $0c, $data
mov $addr, 0x00a0 << 24
mov $data, $07
mov $data, $08
mov $addr, 0xa204 << 16
mov $data, $09
mov $data, $0a
mov $data, $0c
mov $06, 0x6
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

check_init:
brne $rem, 0x8, #reject
nop
brne $0b, 0x0, #reject
nop
mov $09, $data
mov $0a, 0x2f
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
brne $09, 0x0, #reject
nop
mov $09, $data
brne $09, 0x0, #reject
nop
mov $0b, 0x1
mov $06, 0x4
waitin
mov $01, $data

check_whereami:
brne $rem, 0x2, #reject
nop
brne $0b, 0x1, #reject
nop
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
