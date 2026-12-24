; SPDX-License-Identifier: MIT
; Synthetic A6xx QRisc execution probe for the Mesa emulator.
; No GPU or peripheral registers and no vendor instructions are used.
[016ee001]
mov $04, 0x37a0
mov $05, 0
mov $06, 3
tick:
add $04, $04, 0x13
add $05, $05, 1
sub $06, $06, 1
brne $06, 0x0, #tick
nop
waitin
nop
