/* SPDX-License-Identifier: MIT */
#include "ap-arc-vote.h"

enum sunfish_ap_arc_result sunfish_ap_arc_init(
	struct sunfish_ap_arc_vote *state, uint32_t gfx_vlvl, uint32_t mx_vlvl)
{
	if (!state || !state->set_mx || !state->set_gfx || mx_vlvl < gfx_vlvl)
		return SUNFISH_AP_ARC_INVALID;
	state->gfx_vlvl = gfx_vlvl;
	state->mx_vlvl = mx_vlvl;
	state->faulted = 0;
	return SUNFISH_AP_ARC_OK;
}

enum sunfish_ap_arc_result sunfish_ap_arc_apply(
	struct sunfish_ap_arc_vote *state,
	const struct sunfish_hfi_dcvs_vote *vote)
{
	if (!state || !vote || !state->set_mx || !state->set_gfx)
		return SUNFISH_AP_ARC_INVALID;
	if (state->faulted)
		return SUNFISH_AP_ARC_FAULTED;
	if (vote->freq_index == 255)
		return SUNFISH_AP_ARC_OK;
	if (!vote->gfx_vlvl || vote->mx_vlvl < vote->gfx_vlvl)
		return SUNFISH_AP_ARC_INVALID;

	/* Keep MX adequate throughout the transition. */
	if (vote->mx_vlvl > state->mx_vlvl) {
		if (state->set_mx(state->user, vote->mx_vlvl))
			goto io_error;
		state->mx_vlvl = vote->mx_vlvl;
	}
	if (vote->gfx_vlvl != state->gfx_vlvl) {
		if (state->set_gfx(state->user, vote->gfx_vlvl))
			goto io_error;
		state->gfx_vlvl = vote->gfx_vlvl;
	}
	if (vote->mx_vlvl < state->mx_vlvl) {
		if (state->set_mx(state->user, vote->mx_vlvl))
			goto io_error;
		state->mx_vlvl = vote->mx_vlvl;
	}
	return SUNFISH_AP_ARC_OK;

io_error:
	/* The failing operation may have reached hardware. Do not retry or lower
	 * a dependency based on an unverified state. */
	state->faulted = 1;
	return SUNFISH_AP_ARC_IO_ERROR;
}
