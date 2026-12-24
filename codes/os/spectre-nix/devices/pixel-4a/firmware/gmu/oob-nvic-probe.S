/* SPDX-License-Identifier: MIT */
/* Sample all eight Cortex-M3 NVIC pending words around an AP OOB request. */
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
    ldr r4, =0xe000e200
    ldr r5, =0x40120
    movs r6, #0
baseline:
    ldr r0, [r4, r6, lsl #2]
    str r0, [r5, r6, lsl #2]
    adds r6, #1
    cmp r6, #8
    bne baseline
    ldr r5, =0x40110
    ldr r7, =0x4f4f4231
    dmb sy
    str r7, [r5]
    ldr r5, =0x40140
sample:
    movs r6, #0
sample_word:
    ldr r0, [r4, r6, lsl #2]
    str r0, [r5, r6, lsl #2]
    adds r6, #1
    cmp r6, #8
    bne sample_word
    dmb sy
    b sample
