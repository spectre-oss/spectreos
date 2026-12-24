/* SPDX-License-Identifier: MIT */
#ifndef SUNFISH_DCVS_AP_MAILBOX_H
#define SUNFISH_DCVS_AP_MAILBOX_H

#include "dcvs-mailbox.h"

typedef void (*sunfish_dcvs_ap_write)(void *user, uint32_t word_offset,
				     uint32_t value);
typedef uint32_t (*sunfish_dcvs_ap_read)(void *user, uint32_t word_offset);
typedef void (*sunfish_dcvs_ap_step)(void *user);

struct sunfish_dcvs_ap_mailbox {
	sunfish_dcvs_ap_write write;
	sunfish_dcvs_ap_read read;
	sunfish_dcvs_ap_step fence;
	sunfish_dcvs_ap_step pause;
	void *user;
	uint32_t next_seq;
	uint32_t faulted;
};

enum sunfish_dcvs_ap_result {
	SUNFISH_DCVS_AP_OK = 0,
	SUNFISH_DCVS_AP_INVALID = -1,
	SUNFISH_DCVS_AP_TIMEOUT = -2,
	SUNFISH_DCVS_AP_CORE_ERROR = -3,
};

/* Call only while the independent GMU core is stopped/reset. */
enum sunfish_dcvs_ap_result sunfish_dcvs_ap_mailbox_init(
	struct sunfish_dcvs_ap_mailbox *transport);

/* Caller serializes requests and supplies MMIO-ordered read/write callbacks.
 * A timeout poisons the channel until the core is reset and init is called. */
enum sunfish_dcvs_ap_result sunfish_dcvs_ap_mailbox_request(
	struct sunfish_dcvs_ap_mailbox *transport, uint32_t ack_option,
	uint32_t perf_setting, uint32_t bw_setting, uint32_t max_polls,
	uint32_t *core_result);

#endif
