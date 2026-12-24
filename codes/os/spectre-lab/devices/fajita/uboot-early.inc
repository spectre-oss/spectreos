// SPDX-License-Identifier: GPL-2.0+
#include <asm/sections.h>
#include <image.h>
#include <hang.h>
#include "fajita-payload.h"

/* Enter from board_f's external FDT selection, before relocation or DM.
 * ABL decompressed the whole stage into one ARM64 Image allocation. */
static void fajita_early(void *dt)
{
	ulong start = (ulong)__image_copy_start, src = start + SZ_4M;
	ulong entry, size, rd, end;
	int chosen = fdt_path_offset(dt, "/chosen"), len;
	char *args, *tag;
	const char placeholder[] = "lab_stage=await-early-f8c04469";
	void (*linux_entry)(void *, ulong, ulong, ulong);

	if (chosen < 0 || fdt_node_check_compatible(dt, 0, "oneplus,fajita"))
		hang();
	rd = fdtdec_get_uint64(dt, chosen, "linux,initrd-start", 0) ?:
	     fdtdec_get_uint(dt, chosen, "linux,initrd-start", 0);
	end = fdtdec_get_uint64(dt, chosen, "linux,initrd-end", 0) ?:
	      fdtdec_get_uint(dt, chosen, "linux,initrd-end", 0);
	if (!rd || end <= rd || end - rd != LAB_INITRD ||
	    booti_setup(src, &entry, &size, false) ||
	    entry < src || entry - src >= SZ_2M ||
	    size < LAB_IMAGE || size > SZ_32M ||
	    (rd < entry + size && end > src) ||
	    ((ulong)dt < entry + size && (ulong)dt + fdt_totalsize(dt) > src))
		hang();
	args = fdt_getprop_w(dt, chosen, "bootargs", &len);
	if (!args || len < sizeof(placeholder) || args[len - 1])
		hang();
	tag = strstr(args, placeholder);
	if (!tag)
		hang();
	if (src != entry)
		memmove((void *)entry, (void *)src, LAB_IMAGE);
	memcpy(tag + sizeof("lab_stage=") - 1, "uboot", 5);
	asm volatile("msr daifset, #0xf\n dsb sy\n ic iallu\n dsb sy\n isb" ::: "memory");
	linux_entry = (void *)entry;
	linux_entry(dt, 0, 0, 0);
	hang();
}
