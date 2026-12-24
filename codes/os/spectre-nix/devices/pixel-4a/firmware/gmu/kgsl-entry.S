/* SPDX-License-Identifier: MIT */
/* Diagnostic reset entry; host provides the validated GMU IOVA at 0x40100. */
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
    movs r5, #0
    movs r6, #0
loop:
    ldr r0, [r4]
    movw r1, #4152
    mov r2, r0
    ldr r3, =sunfish_hfi_v1_endpoint
    movs r7, #0
    push {r7, lr}
    bl sunfish_kgsl_hfi_service
    add sp, sp, #8
    cmp r6, #0
    ite eq
    orreq r5, r5, r0
    orrne r5, r5, r0, lsl #8
    cmp r0, #2
    bne publish
    cmp r6, #0
    bne publish
    movs r6, #1
    b loop
publish:
    orr r5, r5, #0x80000000
    dmb sy
    str r5, [r4, #4]
    dsb sy
park:
    b park
