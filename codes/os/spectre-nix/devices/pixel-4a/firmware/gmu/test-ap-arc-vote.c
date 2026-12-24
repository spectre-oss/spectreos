/* SPDX-License-Identifier: MIT */
#include "ap-arc-vote.h"

#include <assert.h>

struct mock {
	char order[8];
	unsigned int used;
	char fail_on;
};

static int mx(void *user, uint32_t level)
{
	struct mock *mock = user;
	assert(level <= 384);
	mock->order[mock->used++] = 'm';
	return mock->fail_on == 'm';
}

static int gfx(void *user, uint32_t level)
{
	struct mock *mock = user;
	assert(level <= 416);
	mock->order[mock->used++] = 'g';
	return mock->fail_on == 'g';
}

int main(void)
{
	struct mock mock = { 0 };
	struct sunfish_ap_arc_vote state = {
		.set_mx = mx, .set_gfx = gfx, .user = &mock,
	};
	struct sunfish_hfi_dcvs_vote vote = {
		.freq_index = 5, .gfx_vlvl = 256, .mx_vlvl = 320,
	};
	assert(sunfish_ap_arc_init(&state, 0, 0) == SUNFISH_AP_ARC_OK);
	assert(sunfish_ap_arc_apply(&state, &vote) == SUNFISH_AP_ARC_OK);
	assert(mock.used == 2 && mock.order[0] == 'm' && mock.order[1] == 'g');
	assert(state.mx_vlvl == 320 && state.gfx_vlvl == 256);

	mock.used = 0;
	vote.gfx_vlvl = 128;
	vote.mx_vlvl = 192;
	assert(sunfish_ap_arc_apply(&state, &vote) == SUNFISH_AP_ARC_OK);
	assert(mock.used == 2 && mock.order[0] == 'g' && mock.order[1] == 'm');
	assert(state.mx_vlvl == 192 && state.gfx_vlvl == 128);

	mock.used = 0;
	vote.freq_index = 255;
	vote.gfx_vlvl = vote.mx_vlvl = 0;
	assert(sunfish_ap_arc_apply(&state, &vote) == SUNFISH_AP_ARC_OK);
	assert(mock.used == 0 && state.mx_vlvl == 192);

	vote.freq_index = 5;
	vote.gfx_vlvl = 256;
	vote.mx_vlvl = 320;
	mock.fail_on = 'g';
	mock.used = 0;
	assert(sunfish_ap_arc_apply(&state, &vote) == SUNFISH_AP_ARC_IO_ERROR);
	assert(mock.used == 2 && mock.order[0] == 'm' && mock.order[1] == 'g');
	assert(state.faulted && state.mx_vlvl == 320);
	mock.used = 0;
	assert(sunfish_ap_arc_apply(&state, &vote) == SUNFISH_AP_ARC_FAULTED);
	assert(mock.used == 0);

	assert(sunfish_ap_arc_init(&state, 256, 320) == SUNFISH_AP_ARC_OK);
	mock.fail_on = 0;
	mock.used = 0;
	vote.gfx_vlvl = 384;
	vote.mx_vlvl = 320;
	assert(sunfish_ap_arc_apply(&state, &vote) == SUNFISH_AP_ARC_INVALID);
	assert(mock.used == 0);
	return 0;
}
