// SPDX-License-Identifier: GPL-2.0+
#include <u-boot/crc.h>
#include <gzip.h>
#include <hang.h>
#include "fajita-payload.h"

/* The direct Lab log places contiguous DRAM at 0xc0000000..0xf5afffff.
 * Keep the original /memory node intact for Linux. Check ABL's actual
 * map before reserving space for the relocated monitor and its heap.
 */
phys_addr_t board_get_usable_ram_top(phys_size_t total_size)
{
	const void *dt = gd->fdt_blob;
	const u64 low = 0xc0000000, high = 0xf0000000;
	int parent = fdt_path_offset(dt, "/reserved-memory");
	int i, node, len;
	bool covered = false;
	u64 addr, size;

	for (i = 0; i < CONFIG_NR_DRAM_BANKS; i++) {
		addr = prevbl_ddr_banks[i].start;
		size = prevbl_ddr_banks[i].size;
		if (addr <= low && size >= high - addr)
			covered = true;
	}
	if (!covered || parent < 0 ||
	    fdt_address_cells(dt, parent) != 2 || fdt_size_cells(dt, parent) != 2)
		hang();
	fdt_for_each_subnode(node, dt, parent) {
		const fdt64_t *reg = fdt_getprop(dt, node, "reg", &len);

		if (!reg)
			continue;
		if (len % 16)
			hang();
		for (i = 0; i < len / 8; i += 2) {
			addr = get_unaligned_be64(reg + i);
			size = get_unaligned_be64(reg + i + 1);
			if (addr < high && size && (addr >= low || size > low - addr))
				hang();
		}
	}
	for (i = 0; i < fdt_num_mem_rsv(dt); i++) {
		if (fdt_get_mem_rsv(dt, i, &addr, &size) ||
		    (addr < high && size && (addr >= low || size > low - addr)))
			hang();
	}
	return high;
}

static u64 chosen_addr(const void *dt, int node, const char *name)
{
	return fdtdec_get_uint64(dt, node, name, 0) ?:
		fdtdec_get_uint(dt, node, name, 0);
}

/* Never run a device scan. ABL supplies the DT and one packed RAM payload. */
int board_late_init(void)
{
	const void *dt = gd->fdt_blob;
	int node = fdt_path_offset(dt, "/chosen");
	phys_addr_t base = 0xd0000000;
	ulong src, end, rd, tree, len = LAB_PACKED;
	char args[200], command[96];

	if (node < 0 || fdt_node_check_compatible(dt, 0, "oneplus,fajita") ||
	    fdt_totalsize(dt) > SZ_1M)
		return -EINVAL;
	src = chosen_addr(dt, node, "linux,initrd-start");
	end = chosen_addr(dt, node, "linux,initrd-end");
	if (!src || end <= src || end - src != LAB_PACKED + LAB_INITRD ||
	    LAB_IMAGE > SZ_32M || LAB_INITRD > SZ_16M)
		return -EINVAL;
	if (lmb_alloc_mem(LMB_MEM_ALLOC_MAX, SZ_2M, &base, SZ_64M, LMB_NONE) ||
	    base < 0xc0000000 || base > 0xcc000000 || (base & (SZ_2M - 1)) ||
	    (src < base + SZ_64M && end > base))
		return -ENOMEM;
	rd = base + SZ_32M;
	tree = rd + SZ_16M;
	if (gunzip((void *)base, SZ_32M, (void *)src, &len) || len != LAB_IMAGE)
		return -EINVAL;
	memcpy((void *)rd, (void *)(src + LAB_PACKED), LAB_INITRD);
	if (crc32(0, (void *)base, LAB_IMAGE) != LAB_IMAGE_CRC ||
	    crc32(0, (void *)rd, LAB_INITRD) != LAB_INITRD_CRC ||
	    fdt_open_into(dt, (void *)tree, SZ_1M))
		return -EINVAL;
	snprintf(args, sizeof(args),
		 "console=tty0 rdinit=/init panic=12 loglevel=5 lab_stage=uboot-f8c04469 lab_map=%lx,%lx,%lx",
		 (ulong)base, rd, tree);
	snprintf(command, sizeof(command), "booti %lx %lx:%x %lx",
		 (ulong)base, rd, LAB_INITRD, tree);
	if (env_set("bootargs", args) ||
	    env_set("initrd_high", "ffffffffffffffff") ||
	    env_set("fdt_high", "ffffffffffffffff") ||
	    env_set("fajita_chain", command))
		return -EINVAL;
	return 0;
}
