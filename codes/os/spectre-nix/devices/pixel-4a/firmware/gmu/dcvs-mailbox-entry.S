/* SPDX-License-Identifier: MIT */
/* One-shot GMU-side mailbox transport probe; no vote register writes. */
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
    bl sunfish_dcvs_mailbox_probe_main
park:
    b park
