/* SPDX-License-Identifier: MIT */
#ifndef SUNFISH_AP_ARC_VOTE_H
#define SUNFISH_AP_ARC_VOTE_H

#include "hfi-v1-endpoint.h"

typedef int (*sunfish_ap_set_arc_level)(void *user, uint32_t vlvl);

struct sunfish_ap_arc_vote {
	sunfish_ap_set_arc_level set_mx;
	sunfish_ap_set_arc_level set_gfx;
	void *user;
	uint32_t mx_vlvl;
	uint32_t gfx_vlvl;
	uint32_t faulted;
};

enum sunfish_ap_arc_result {
	SUNFISH_AP_ARC_OK = 0,
	SUNFISH_AP_ARC_INVALID = -1,
	SUNFISH_AP_ARC_IO_ERROR = -2,
	SUNFISH_AP_ARC_FAULTED = -3,
};

/* Initial levels must be known, not assumed from an already running device.
 * Callbacks return zero only after the hardware operation succeeds. */
enum sunfish_ap_arc_result sunfish_ap_arc_init(
	struct sunfish_ap_arc_vote *state, uint32_t gfx_vlvl, uint32_t mx_vlvl);

/* A failed hardware call poisons the state: the applied level is unknown. */
enum sunfish_ap_arc_result sunfish_ap_arc_apply(
	struct sunfish_ap_arc_vote *state,
	const struct sunfish_hfi_dcvs_vote *vote);

#endif
