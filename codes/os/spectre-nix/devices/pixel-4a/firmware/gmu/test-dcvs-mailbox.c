/* SPDX-License-Identifier: MIT */
#include "kgsl-hfi-layout.c"
#include "hfi-v1-endpoint.c"
#include "dcvs-mailbox.c"

#include <assert.h>

static int calls;
static int success = 1;

static int apply_vote(const struct sunfish_hfi_dcvs_vote *vote, void *user)
{
	(void)user;
	assert(vote->freq_index == 5 && vote->bw_index == 255);
	assert(vote->gx_arc_vote == 0x01000305);
	calls++;
	return success;
}

int main(void)
{
	struct sunfish_hfi_backend backend = { .apply_dcvs = apply_vote };
	struct sunfish_dcvs_mailbox box = {
		.magic = SUNFISH_DCVS_MAILBOX_MAGIC,
		.ack_option = 0,
		.perf_setting = 0x30000005,
		.bw_setting = 0x000ff0ff,
	};

	backend.perf_ready = 1;
	backend.active_perf.gx_levels = 8;
	backend.active_perf.gx[5].vote = 0x01000305;
	assert(sunfish_dcvs_mailbox_service(&box, &backend) ==
		SUNFISH_KGSL_HFI_EMPTY);
	__atomic_store_n(&box.request_seq, 1, __ATOMIC_RELEASE);
	assert(sunfish_dcvs_mailbox_service(&box, &backend) ==
		SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(box.response_seq == 1 && box.result ==
		SUNFISH_KGSL_HFI_RESPONSE_READY && calls == 1);
	assert(sunfish_dcvs_mailbox_service(&box, &backend) ==
		SUNFISH_KGSL_HFI_EMPTY && calls == 1);
	box.perf_setting = 0x30000008;
	__atomic_store_n(&box.request_seq, 2, __ATOMIC_RELEASE);
	assert(sunfish_dcvs_mailbox_service(&box, &backend) ==
		SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(box.response_seq == 2 && box.result ==
		SUNFISH_KGSL_HFI_ENDPOINT_ERROR && calls == 1);
	box.perf_setting = 0x30000005;
	success = 0;
	__atomic_store_n(&box.request_seq, 3, __ATOMIC_RELEASE);
	assert(sunfish_dcvs_mailbox_service(&box, &backend) ==
		SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(box.response_seq == 3 && calls == 2);
	box.magic = 0;
	__atomic_store_n(&box.request_seq, 4, __ATOMIC_RELEASE);
	assert(sunfish_dcvs_mailbox_service(&box, &backend) ==
		SUNFISH_KGSL_HFI_MALFORMED);
	assert(box.response_seq == 3 && calls == 2);
	return 0;
}
