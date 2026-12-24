/* SPDX-License-Identifier: MIT */
/* One-shot read-only Cortex-M3 view of AP-visible DCVS DTCM words. */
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
    ldr r0, =0x41ff0
    ldr r1, =0x40108
    ldmia r0!, {r2-r5}
    stmia r1!, {r2-r5}
    ldr r2, =0x314d4150
    str r2, [r1]
    dsb sy
park:
    b park
