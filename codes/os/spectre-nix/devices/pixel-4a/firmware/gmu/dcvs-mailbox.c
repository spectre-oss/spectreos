/* SPDX-License-Identifier: MIT */
#include "dcvs-mailbox.h"

enum sunfish_kgsl_hfi_result sunfish_dcvs_mailbox_service(
	volatile struct sunfish_dcvs_mailbox *mailbox,
	struct sunfish_hfi_backend *backend)
{
	uint32_t seq;
	enum sunfish_kgsl_hfi_result result;

	if (!mailbox || __atomic_load_n(&mailbox->magic, __ATOMIC_ACQUIRE) !=
	    SUNFISH_DCVS_MAILBOX_MAGIC)
		return SUNFISH_KGSL_HFI_MALFORMED;
	seq = __atomic_load_n(&mailbox->request_seq, __ATOMIC_ACQUIRE);
	if (seq == 0 || seq == __atomic_load_n(&mailbox->response_seq,
						  __ATOMIC_ACQUIRE))
		return SUNFISH_KGSL_HFI_EMPTY;
	result = sunfish_gmu_dcvs_register_request(backend,
		mailbox->ack_option, mailbox->perf_setting, mailbox->bw_setting);
	__atomic_store_n(&mailbox->result, (uint32_t)result, __ATOMIC_RELAXED);
	__atomic_store_n(&mailbox->response_seq, seq, __ATOMIC_RELEASE);
	return result;
}
