/* SPDX-License-Identifier: MIT */
#ifndef SUNFISH_DCVS_MAILBOX_H
#define SUNFISH_DCVS_MAILBOX_H

#include "hfi-v1-endpoint.h"

/* Reserved only while the independent GMU firmware owns DTCM. */
#define SUNFISH_DCVS_MAILBOX_CORE_ADDR 0x40180u
#define SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET 0x1c460u
#define SUNFISH_DCVS_MAILBOX_MAGIC 0x53444331u /* SDC1 */

_Static_assert(SUNFISH_DCVS_MAILBOX_AP_WORD_OFFSET ==
	0x1c400u + (SUNFISH_DCVS_MAILBOX_CORE_ADDR - 0x40000u) / 4u,
	"AP and core DTCM mailbox addresses disagree");

struct sunfish_dcvs_mailbox {
	uint32_t magic;
	uint32_t request_seq;
	uint32_t ack_option;
	uint32_t perf_setting;
	uint32_t bw_setting;
	uint32_t response_seq;
	uint32_t result;
	uint32_t reserved;
};

_Static_assert(sizeof(struct sunfish_dcvs_mailbox) == 32,
	"DCVS mailbox layout must be eight words");
_Static_assert(offsetof(struct sunfish_dcvs_mailbox, response_seq) == 20,
	"DCVS response sequence offset changed");

/* AP must publish request_seq last; GMU publishes response_seq last. */
enum sunfish_kgsl_hfi_result sunfish_dcvs_mailbox_service(
	volatile struct sunfish_dcvs_mailbox *mailbox,
	struct sunfish_hfi_backend *backend);

#endif
