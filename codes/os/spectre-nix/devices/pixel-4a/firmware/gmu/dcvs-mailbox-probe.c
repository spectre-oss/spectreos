/* SPDX-License-Identifier: MIT */
#include "dcvs-mailbox.h"

static int mock_apply(const struct sunfish_hfi_dcvs_vote *vote, void *user)
{
	(void)user;
	return vote->freq_index == 5 && vote->bw_index == 255 &&
		vote->gx_arc_vote == 0x01000305;
}

void sunfish_dcvs_mailbox_probe_main(void)
{
	volatile struct sunfish_dcvs_mailbox *mailbox =
		(volatile struct sunfish_dcvs_mailbox *)
		SUNFISH_DCVS_MAILBOX_CORE_ADDR;
	struct sunfish_hfi_backend backend;

	backend.apply_dcvs = mock_apply;
	backend.user = 0;
	backend.perf_ready = 1;
	backend.active_perf.gx_levels = 8;
	backend.active_perf.gx[5].vote = 0x01000305;
	for (;;)
		(void)sunfish_dcvs_mailbox_service(mailbox, &backend);
}
