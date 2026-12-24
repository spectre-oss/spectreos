/* SPDX-License-Identifier: MIT */
#include "kgsl-hfi-layout.c"
#include "hfi-v1-endpoint.c"
#include "ap-arc-vote.c"
#include "pixel-hfi-vote-fixture.h"

#include <assert.h>
#include <string.h>

enum { TEST_REGION_WORDS = 56 + 4 * 1024 };

struct apply_state {
	uint32_t expected_id;
	uint32_t expected_freq;
	uint32_t expected_bw;
	int calls;
	int success;
};

struct arc_trace {
	struct sunfish_ap_arc_vote arc;
	uint32_t levels[4];
	uint32_t domains[4];
	int calls;
	int fail_on;
};

static int arc_set_mx(void *user, uint32_t level)
{
	struct arc_trace *trace = user;
	trace->domains[trace->calls] = 1;
	trace->levels[trace->calls++] = level;
	return trace->calls == trace->fail_on ? -1 : 0;
}

static int arc_set_gfx(void *user, uint32_t level)
{
	struct arc_trace *trace = user;
	trace->domains[trace->calls] = 2;
	trace->levels[trace->calls++] = level;
	return trace->calls == trace->fail_on ? -1 : 0;
}

static int arc_apply_dcvs(const struct sunfish_hfi_dcvs_vote *vote, void *user)
{
	struct arc_trace *trace = user;
	return sunfish_ap_arc_apply(&trace->arc, vote) == SUNFISH_AP_ARC_OK;
}

static int arc_accept_perf(const struct sunfish_hfi_perf_plan *plan, void *user)
{
	(void)user;
	return plan->gx_levels == 8;
}

static int record_dcvs_apply(const struct sunfish_hfi_dcvs_vote *vote,
			     void *user)
{
	struct apply_state *state = user;
	assert(state->expected_id == 30);
	assert(vote->freq_index == state->expected_freq);
	assert(vote->bw_index == state->expected_bw);
	if (vote->freq_index == 5) {
		assert(vote->gx_arc_vote == 0x01000305);
		assert(vote->gfx_vlvl == 256 && vote->mx_vlvl == 320);
	}
	if (vote->freq_index == 255) {
		assert(vote->gx_arc_vote == 0);
		assert(vote->gfx_vlvl == 0 && vote->mx_vlvl == 0);
	}
	if (vote->bw_index == 11)
		assert(vote->ddr_data[0] == 0x60003fb3);
	if (vote->bw_index == 255)
		assert(vote->ddr_data[0] == 0);
	state->calls++;
	return state->success;
}

static int record_apply(const uint32_t *request, size_t words, void *user)
{
	struct apply_state *state = user;
	assert((request[0] & 0xff) == state->expected_id);
	assert(words == ((request[0] >> 8) & 0xff));
	state->calls++;
	return state->success;
}

static int record_perf_apply(const struct sunfish_hfi_perf_plan *plan,
			     void *user)
{
	struct apply_state *state = user;
	assert(state->expected_id == 4);
	assert(plan->gx_levels == 8 && plan->cx_levels == 2);
	assert(plan->gx[0].vote == 0 && plan->gx[0].freq_khz == 0);
	assert(plan->gx[1].vote == 0x00400202 &&
	       plan->gx[1].freq_khz == 180000);
	assert(plan->gx[7].vote == 0x01800407 &&
	       plan->gx[7].freq_khz == 700000);
	assert(plan->cx[1].vote == 0x00400202 &&
	       plan->cx[1].freq_khz == 200000);
	assert(plan->gx[8].vote == 0 && plan->cx[2].freq_khz == 0);
	state->calls++;
	return state->success;
}

static int record_bw_apply(const struct sunfish_hfi_bw_plan *plan, void *user)
{
	struct apply_state *state = user;
	assert(state->expected_id == 3);
	assert(plan->levels == 12);
	assert(plan->cnoc_wait_mask == 1 && plan->ddr_wait_mask == 1);
	assert(plan->cnoc_addr[0] == 0x50034 && plan->cnoc_addr[1] == 0x5007c);
	assert(plan->cnoc_data[0][0] == 0x40000000);
	assert(plan->cnoc_data[1][0] == 0x60000001);
	assert(plan->ddr_addr[0] == 0x50000 && plan->ddr_addr[1] == 0x5003c);
	assert(plan->ddr_addr[2] == 0x5000c);
	assert(plan->ddr_data[0][0] == 0x40000000);
	assert(plan->ddr_data[1][0] == 0x60000387);
	assert(plan->ddr_data[11][0] == 0x60003fb3);
	state->calls++;
	return state->success;
}

static void init_layout(uint32_t *region, uint32_t iova)
{
	static const uint32_t types[] = { 0xa00, 0xa04, 0x2805, 0x1401 };
	memset(region, 0, TEST_REGION_WORDS * sizeof(*region));
	region[1] = 54;
	region[2] = 6;
	region[3] = 12;
	region[4] = region[5] = 4;
	for (size_t i = 0; i < 4; i++) {
		uint32_t *h = region + 6 + 12 * i;
		h[0] = i == 3 ? 0 : 1;
		h[1] = iova + (56 + i * 1024) * 4;
		h[2] = types[i];
		h[3] = 1024;
		h[6] = h[7] = h[8] = 1;
	}
}

int main(void)
{
	uint32_t region[TEST_REGION_WORDS];
	const uint32_t iova = 0x20000;
	uint32_t *command = region + 56;
	uint32_t *response = command + 1024;
	init_layout(region, iova);

	/* INIT is deliberately placed across the end of the command ring. */
	command[1022] = 0x00100500;
	command[1023] = 0;
	command[0] = 0x30000;
	command[1] = 16384;
	command[2] = 1;
	region[6 + 10] = 1022;
	region[6 + 11] = 3;
	region[6 + 12 + 10] = 1022;
	region[6 + 12 + 11] = 1022;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(region[6 + 10] == 3 && region[6 + 12 + 11] == 1);
	assert(response[1022] == 0x0012037e);
	assert(response[1023] == 0x00100500);
	assert(response[0] == 0);

	command[3] = 0x00200201;
	command[4] = 0x100a0000;
	region[6 + 11] = 5;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 5);
	assert(response[1] == 0x0022047e);
	assert(response[2] == 0x00200201);
	assert(response[3] == 0 && response[4] == 0x10000000);
	/* An incompatible HFI major version must not consume or ACK. */
	command[5] = 0x00300201;
	command[6] = 0x20000000;
	region[6 + 11] = 7;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 5);

	/* Unsupported START must not consume the request or publish a reply. */
	command[5] = 0x0030010a;
	region[6 + 11] = 6;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 5);
	/* A runtime vote without an accepted performance table stays pending. */
	command[5] = 0x0030041e;
	command[6] = 1;
	command[7] = 5;
	command[8] = 255;
	region[6 + 11] = 9;
	struct apply_state early_state = { .expected_id = 30 };
	struct sunfish_hfi_backend early_backend = {
		.apply_dcvs = record_dcvs_apply,
		.user = &early_state,
	};
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &early_backend) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(early_state.calls == 0 && region[6 + 10] == 5);

	/* Measured Pixel shape: 8 GPU and 2 GMU levels in 43 words. */
	memcpy(command + 5, pixel_perf_words, sizeof(pixel_perf_words));
	region[6 + 11] = 48;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 5);
	command[6] = 17;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[6] = pixel_perf_words[1];
	command[5 + 20] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[5 + 20] = 0;
	command[5 + 5] ^= 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);

	/* Measured Pixel shape: 12 bandwidth levels and 2 CNOC commands. */
	memcpy(command + 5, pixel_bw_words, sizeof(pixel_bw_words));
	region[6 + 11] = 165;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 5);
	command[5 + 6] = 0x50035;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[5 + 6] = pixel_bw_words[6];
	command[5 + 8] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[5 + 8] = 0;
	command[5 + 27] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[5 + 27] = 0;
	command[5 + 35] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[5 + 35] = 0;
	command[5 + 43] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[5 + 43] = 0;
	command[5 + 159] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);

	command[5] = 0x00300205;
	command[6] = 0;
	region[6 + 11] = 7;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 5);

	/* A mock backend may ACK only after the table is validated and applied. */
	init_layout(region, iova);
	memcpy(command, pixel_perf_words, sizeof(pixel_perf_words));
	region[6 + 11] = 43;
	struct apply_state state = { .expected_id = 4 };
	struct sunfish_hfi_backend backend = {
		.apply_perf = record_perf_apply,
		.apply_bw = record_bw_apply,
		.apply_dcvs = record_dcvs_apply,
		.apply_test = record_apply,
		.user = &state,
	};
	region[6 + 12 + 11] = 1021;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.calls == 0 && region[6 + 10] == 0);
	region[6 + 12 + 11] = 0;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.calls == 1 && region[6 + 10] == 0);
	state.success = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.calls == 2 && region[6 + 10] == 43);
	assert(backend.perf_ready == 1 && backend.active_perf.gx[5].vote == 0x01000305);
	assert(region[6 + 12 + 11] == 3 && response[2] == 0);
	assert(response[1] == pixel_perf_words[0]);

	memcpy(command + 43, pixel_bw_words, sizeof(pixel_bw_words));
	region[6 + 11] = 203;
	state.expected_id = 3;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.calls == 3 && region[6 + 10] == 203);
	assert(backend.bw_ready == 1 && backend.active_bw.ddr_data[11][0] == 0x60003fb3);
	assert(region[6 + 12 + 11] == 6 && response[4] == pixel_bw_words[0]);

	/* Live Sunfish uses register/OOB DCVS, with these KGSL-packed values. */
	state.expected_id = 30;
	state.expected_freq = 5;
	state.expected_bw = 255;
	uint32_t ack_bit = 0, return_value = 0;
	assert(sunfish_gmu_dcvs_oob_request(&backend, 0, 0,
		0x30000005, 0x000ff0ff, &ack_bit, &return_value) ==
		SUNFISH_KGSL_HFI_EMPTY);
	assert(ack_bit == 0 && state.calls == 3);
	assert(sunfish_gmu_dcvs_oob_request(&backend, 1u << 23, 0,
		0x30000005, 0x000ff0ff, &ack_bit, &return_value) ==
		SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(ack_bit == (1u << 31) && return_value == 0 && state.calls == 4);
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000005,
		0x000ff0ff) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.calls == 5);
	assert(sunfish_gmu_dcvs_register_request(&backend, 1, 0x30000005,
		0x000ff0ff) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	ack_bit = 0xffffffff;
	assert(sunfish_gmu_dcvs_oob_request(&backend, 1u << 23, 1,
		0x30000005, 0x000ff0ff, &ack_bit, &return_value) ==
		SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(ack_bit == 0);
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000105,
		0x000ff0ff) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000005,
		0x000fe0ff) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000008,
		0x000ff0ff) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.calls == 5);
	backend.perf_ready = 0;
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000005,
		0x000ff0ff) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	backend.perf_ready = 1;
	state.success = 0;
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000005,
		0x000ff0ff) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.calls == 6);
	state.success = 1;
	state.calls = 3; /* Resume the ring-response sequence independently. */

	command[203] = 0x00500205;
	command[204] = 0;
	region[6 + 11] = 205;
	state.expected_id = 5;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.calls == 4 && region[6 + 10] == 205);
	assert(region[6 + 12 + 11] == 9 && response[7] == command[203]);

	/* The Pixel's measured frequency index 5 selects GFX 5 and MX 3. */
	command[205] = 0x0060041e;
	command[206] = 1;
	command[207] = 5;
	command[208] = 255;
	region[6 + 11] = 209;
	state.expected_id = 30;
	state.expected_freq = 5;
	state.expected_bw = 255;
	state.success = 0;
	backend.apply_dcvs = NULL;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(state.calls == 4 && region[6 + 10] == 205);
	backend.apply_dcvs = record_dcvs_apply;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.calls == 5 && region[6 + 10] == 205 && region[6 + 12 + 11] == 9);
	state.success = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.calls == 6 && region[6 + 10] == 209 && region[6 + 12 + 11] == 12);
	assert(response[10] == command[205] && response[11] == 0);

	/* Neither a missing vote nor an out-of-range index may reach hardware. */
	command[209] = 0x0070041e;
	command[210] = 1;
	command[211] = 255;
	command[212] = 255;
	region[6 + 11] = 213;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[211] = 8;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	command[211] = 5;
	command[210] = 0;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.calls == 6 && region[6 + 10] == 209 && region[6 + 12 + 11] == 12);

	/* A bandwidth-only selection remains typed and bounded if requested. */
	command[210] = 1;
	command[211] = 255;
	command[212] = 11;
	state.expected_freq = 255;
	state.expected_bw = 11;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.calls == 7 && region[6 + 10] == 213);

	/* A new HFI initialization invalidates both prior vote tables. */
	command[213] = 0x00800500;
	command[214] = 0;
	command[215] = 0x30000;
	command[216] = 16384;
	command[217] = 1;
	region[6 + 11] = 218;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(backend.perf_ready == 0 && backend.bw_ready == 0);
	command[218] = 0x0090041e;
	command[219] = 1;
	command[220] = 5;
	command[221] = 255;
	region[6 + 11] = 222;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(state.calls == 7 && region[6 + 10] == 218);

	/* Reinstall a measured table, then drive ordered AP votes from the
	 * decoded register/OOB DCVS request rather than a hand-built vote. */
	struct arc_trace trace = {
		.arc = { .set_mx = arc_set_mx, .set_gfx = arc_set_gfx },
	};
	trace.arc.user = &trace;
	assert(sunfish_ap_arc_init(&trace.arc, 64, 192) == SUNFISH_AP_ARC_OK);
	backend.apply_perf = arc_accept_perf;
	backend.apply_dcvs = arc_apply_dcvs;
	backend.user = &trace;
	memcpy(command + 218, pixel_perf_words, sizeof(pixel_perf_words));
	region[6 + 11] = 261;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(backend.perf_ready == 1);
	assert(sunfish_gmu_dcvs_oob_request(&backend, 1u << 23, 0,
		0x30000005, 0x000ff0ff, &ack_bit, &return_value) ==
		SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(ack_bit == (1u << 31) && return_value == 0);
	assert(trace.calls == 2 && trace.domains[0] == 1 &&
		trace.levels[0] == 320 && trace.domains[1] == 2 &&
		trace.levels[1] == 256);
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000001,
		0x000ff0ff) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(trace.calls == 4 && trace.domains[2] == 2 &&
		trace.levels[2] == 64 && trace.domains[3] == 1 &&
		trace.levels[3] == 192);
	trace.calls = 0;
	trace.fail_on = 1;
	ack_bit = 0;
	assert(sunfish_gmu_dcvs_oob_request(&backend, 1u << 23, 0,
		0x30000005, 0x000ff0ff, &ack_bit, &return_value) ==
		SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(ack_bit == 0 && trace.arc.faulted == 1 && trace.calls == 1);
	assert(sunfish_gmu_dcvs_register_request(&backend, 0, 0x30000005,
		0x000ff0ff) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(trace.calls == 1);
}
