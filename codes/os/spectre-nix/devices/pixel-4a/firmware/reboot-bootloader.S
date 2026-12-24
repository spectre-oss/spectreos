/* SPDX-License-Identifier: MIT */
/* BusyBox reboot -f has no RESTART2 command argument. */
#include <asm/unistd.h>
#include <linux/reboot.h>

.text
.global _start
_start:
	ldr w0, =LINUX_REBOOT_MAGIC1
	ldr w1, =LINUX_REBOOT_MAGIC2
	ldr w2, =LINUX_REBOOT_CMD_RESTART2
	adr x3, target
	mov x8, #__NR_reboot
	svc #0
	/* Only reached on failure. Let init run the old fallback. */
	mov x0, #1
	mov x8, #__NR_exit
	svc #0
target:
	.asciz "bootloader"
.section .note.GNU-stack,"",%progbits
