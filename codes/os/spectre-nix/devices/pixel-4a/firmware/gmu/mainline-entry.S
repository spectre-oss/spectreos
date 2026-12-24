/* SPDX-License-Identifier: MIT */
/* Diagnostic reset entry for the opt-in SHF1 DTCM HFI handoff. */
.syntax unified
.cpu cortex-m3
.thumb
.text
.balign 4
.global vectors
vectors:
    .word 0x44000
    .word reset_handler

.thumb_func
reset_handler:
    cpsid i
    ldr r4, =0x40100
    ldr r0, [r4, #8]
    ldr r1, =0x53484631
    cmp r0, r1
    bne bad_handoff
    ldr r1, [r4, #4]
    movw r0, #4096
    cmp r1, r0
    bne bad_handoff
    movs r5, #0
service:
    ldr r0, [r4]
    movw r1, #4096
    mov r2, r0
    ldr r3, =sunfish_hfi_v1_endpoint
    movs r7, #0
    push {r7, lr}
    bl sunfish_mainline_hfi_service
    add sp, sp, #8
    cmp r0, #2
    bne publish
    adds r5, r5, #1
    cmp r5, #5
    blo service
publish:
    lsl r5, r5, #8
    orr r5, r5, r0
    orr r5, r5, #0x80000000
    dmb sy
    str r5, [r4, #0x10]
    dsb sy
park:
    b park
bad_handoff:
    ldr r5, =0x80000001
    str r5, [r4, #0x10]
    b park
