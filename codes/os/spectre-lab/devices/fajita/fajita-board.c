// SPDX-License-Identifier: GPL-2.0-only
// OnePlus public project_info.h layouts at 228c16bfcd256a546e3fde375215f6072135588f.
// Read only the board revision subset. No GPIO probing or SMEM allocation.
#include <linux/init.h>
#include <linux/of.h>
#include <linux/soc/qcom/smem.h>
#include <linux/unaligned.h>

static int __init fajita_board_sample(void)
{
	const u8 *record;
	size_t size;
	unsigned int hw, board;

	if (!of_machine_is_compatible("oneplus,fajita"))
		return 0;
	record = qcom_smem_get(QCOM_SMEM_HOST_ANY, 136, &size);
	if (IS_ERR_OR_NULL(record)) {
		pr_info("lab-board unavailable\n");
		return 0;
	}
	switch (size) {
	case 68:
	case 72: /* 8-byte aligned allocation */
		hw = 8;
		board = 64;
		break;
	case 128:
		hw = 44;
		board = 108;
		break;
	default:
		pr_info("lab-board unknown-layout size=%zu\n", size);
		return 0;
	}
	pr_info("lab-board size=%zu hw=%u rf1=%u rf2=%u rf3=%u aboard=%u\n",
		size, get_unaligned_le32(record + hw),
		get_unaligned_le32(record + hw + 4),
		get_unaligned_le32(record + hw + 8),
		get_unaligned_le32(record + hw + 12),
		get_unaligned_le32(record + board));
	return 0;
}
late_initcall_sync(fajita_board_sample);
