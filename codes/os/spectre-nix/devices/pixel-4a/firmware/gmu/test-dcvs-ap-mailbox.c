/* SPDX-License-Identifier: MIT */
#include "kgsl-hfi-layout.c"
#include "hfi-v1-endpoint.c"
#include "dcvs-mailbox.c"
#include "dcvs-ap-mailbox.c"

#include <assert.h>

struct lab {
	struct sunfish_dcvs_mailbox words;
	struct sunfish_hfi_backend backend;
	struct sunfish_dcvs_ap_mailbox ap;
	int process;
	int callback_ok;
	int callback_calls;
};

static void write_word(void *user, uint32_t offset, uint32_t value)
{
	struct lab *lab = user;
	assert(offset >= SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET);
	assert(offset < SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET + 8);
	((uint32_t *)&lab->words)[offset - SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET] = value;
}

static uint32_t read_word(void *user, uint32_t offset)
{
	struct lab *lab = user;
	assert(offset >= SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET);
	assert(offset < SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET + 8);
	return ((uint32_t *)&lab->words)[offset - SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET];
}

static void fence(void *user)
{
	(void)user;
	__atomic_thread_fence(__ATOMIC_SEQ_CST);
}

static void pause_and_service(void *user)
{
	struct lab *lab = user;
	if (lab->process)
		(void)sunfish_dcvs_mailbox_service(&lab->words, &lab->backend);
}

static int apply_vote(const struct sunfish_hfi_dcvs_vote *vote, void *user)
{
	struct lab *lab = user;
	assert(vote->freq_index == 5 && vote->bw_index == 255);
	assert(vote->gx_arc_vote == 0x01000305);
	lab->callback_calls++;
	return lab->callback_ok;
}

int main(void)
{
	struct lab lab = { 0 };
	uint32_t core_result = 0;

	lab.backend.apply_dcvs = apply_vote;
	lab.backend.user = &lab;
	lab.backend.perf_ready = 1;
	lab.backend.active_perf.gx_levels = 8;
	lab.backend.active_perf.gx[5].vote = 0x01000305;
	lab.ap.write = write_word;
	lab.ap.read = read_word;
	lab.ap.fence = fence;
	lab.ap.pause = pause_and_service;
	lab.ap.user = &lab;
	lab.process = 1;
	lab.callback_ok = 1;
	assert(sunfish_dcvs_ap_mailbox_init(&lab.ap) == SUNFISH_DCVS_AP_OK);
	assert(sunfish_dcvs_ap_mailbox_request(&lab.ap, 0, 0x30000005,
		0x000ff0ff, 2, &core_result) == SUNFISH_DCVS_AP_OK);
	assert(lab.words.request_seq == 1 && lab.words.response_seq == 1 &&
		core_result == SUNFISH_KGSL_HFI_RESPONSE_READY &&
		lab.callback_calls == 1);
	assert(sunfish_dcvs_ap_mailbox_request(&lab.ap, 0, 0x30000008,
		0x000ff0ff, 2, &core_result) == SUNFISH_DCVS_AP_CORE_ERROR);
	assert(lab.words.request_seq == 2 && lab.words.response_seq == 2 &&
		core_result == SUNFISH_KGSL_HFI_ENDPOINT_ERROR &&
		lab.callback_calls == 1);
	lab.callback_ok = 0;
	assert(sunfish_dcvs_ap_mailbox_request(&lab.ap, 0, 0x30000005,
		0x000ff0ff, 2, &core_result) == SUNFISH_DCVS_AP_CORE_ERROR);
	assert(lab.words.response_seq == 3 && lab.callback_calls == 2);
	lab.process = 0;
	assert(sunfish_dcvs_ap_mailbox_request(&lab.ap, 0, 0x30000005,
		0x000ff0ff, 2, &core_result) == SUNFISH_DCVS_AP_TIMEOUT);
	assert(lab.ap.faulted == 1 && lab.words.response_seq == 3);
	assert(sunfish_dcvs_ap_mailbox_request(&lab.ap, 0, 0x30000005,
		0x000ff0ff, 2, &core_result) == SUNFISH_DCVS_AP_INVALID);
	return 0;
}
