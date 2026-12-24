/* SPDX-License-Identifier: GPL-2.0-only */
.text
.global _start
_start:
    mov x0, #0x80000000
    msr hcr_el2, x0
    mov x0, #3
    msr cnthctl_el2, x0
    msr cntvoff_el2, xzr
    mov x0, #0x3c5
    msr spsr_el2, x0
    mov x0, #0x80080000
    msr elr_el2, x0
    mov x0, #0x82000000
    isb
    eret
