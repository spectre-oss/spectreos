/* SPDX-License-Identifier: MIT */
#include "dcvs-ap-mailbox.h"

enum {
	MAGIC = 0,
	REQUEST_SEQ = 1,
	ACK_OPTION = 2,
	PERF_SETTING = 3,
	BW_SETTING = 4,
	RESPONSE_SEQ = 5,
	RESULT = 6,
	RESERVED = 7,
};

static uint32_t addr(uint32_t word)
{
	return SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET + word;
}

static int valid(const struct sunfish_dcvs_ap_mailbox *transport)
{
	return transport && transport->write && transport->read &&
		transport->fence && transport->pause;
}

enum sunfish_dcvs_ap_result sunfish_dcvs_ap_mailbox_init(
	struct sunfish_dcvs_ap_mailbox *transport)
{
	if (!valid(transport))
		return SUNFISH_DCVS_AP_INVALID;
	transport->write(transport->user, addr(MAGIC), 0);
	for (uint32_t i = REQUEST_SEQ; i <= RESERVED; i++)
		transport->write(transport->user, addr(i), 0);
	transport->fence(transport->user);
	transport->write(transport->user, addr(MAGIC),
			 SUNFISH_DCVS_MAILBOX_MAGIC);
	transport->next_seq = 0;
	transport->faulted = 0;
	return SUNFISH_DCVS_AP_OK;
}

enum sunfish_dcvs_ap_result sunfish_dcvs_ap_mailbox_request(
	struct sunfish_dcvs_ap_mailbox *transport, uint32_t ack_option,
	uint32_t perf_setting, uint32_t bw_setting, uint32_t max_polls,
	uint32_t *core_result)
{
	uint32_t seq, reply;

	if (!valid(transport) || transport->faulted || max_polls == 0 ||
	    transport->read(transport->user, addr(MAGIC)) !=
		SUNFISH_DCVS_MAILBOX_MAGIC)
		return SUNFISH_DCVS_AP_INVALID;
	seq = transport->next_seq + 1;
	if (seq == 0)
		seq = 1;
	transport->write(transport->user, addr(ACK_OPTION), ack_option);
	transport->write(transport->user, addr(PERF_SETTING), perf_setting);
	transport->write(transport->user, addr(BW_SETTING), bw_setting);
	transport->fence(transport->user);
	transport->write(transport->user, addr(REQUEST_SEQ), seq);
	transport->next_seq = seq;
	for (uint32_t poll = 0; poll < max_polls; poll++) {
		if (transport->read(transport->user, addr(RESPONSE_SEQ)) == seq) {
			transport->fence(transport->user);
			reply = transport->read(transport->user, addr(RESULT));
			if (core_result)
				*core_result = reply;
			return reply == SUNFISH_KGSL_HFI_RESPONSE_READY ?
				SUNFISH_DCVS_AP_OK : SUNFISH_DCVS_AP_CORE_ERROR;
		}
		if (poll + 1 < max_polls)
			transport->pause(transport->user);
	}
	transport->faulted = 1;
	return SUNFISH_DCVS_AP_TIMEOUT;
}
