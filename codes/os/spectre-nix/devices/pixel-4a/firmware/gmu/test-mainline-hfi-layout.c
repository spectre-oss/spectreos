/* SPDX-License-Identifier: MIT */
#include "mainline-hfi-layout.h"
#include "hfi-v1-endpoint.h"
#include "pixel-hfi-vote-fixture.h"

#include <assert.h>
#include <string.h>

struct mock_state { int perf, bw, test; };

static enum sunfish_kgsl_hfi_result accept(struct sunfish_hfi_ring *commands,
	struct sunfish_hfi_ring *responses, void *context)
{
	(void)context;
	assert(commands->data[0] == 0x1234);
	commands->read_index = 1;
	responses->data[0] = 0x5678;
	responses->write_index = 1;
	return SUNFISH_KGSL_HFI_RESPONSE_READY;
}

static enum sunfish_kgsl_hfi_result defer(struct sunfish_hfi_ring *commands,
	struct sunfish_hfi_ring *responses, void *context)
{
	(void)commands;
	(void)responses;
	(void)context;
	return SUNFISH_KGSL_HFI_BACKEND_MISSING;
}

static int accept_mainline_bw(const struct sunfish_hfi_bw_plan *plan, void *user)
{
	struct mock_state *state = user;
	assert(plan->levels == 1);
	assert(plan->cnoc_addr[0] == 0x5007c && plan->cnoc_addr[1] == 0);
	assert(plan->cnoc_data[0][0] == 0x40000000);
	assert(plan->cnoc_data[1][0] == 0x60000001);
	assert(plan->ddr_addr[0] == 0x50000);
	assert(plan->ddr_addr[1] == 0x5003c);
	assert(plan->ddr_addr[2] == 0x5000c);
	assert(plan->ddr_data[0][0] == 0x40000000);
	state->bw++;
	return 1;
}

static int accept_perf(const struct sunfish_hfi_perf_plan *plan, void *user)
{
	struct mock_state *state = user;
	assert(plan->gx_levels == 8 && plan->cx_levels == 2);
	assert(plan->gx[5].vote == 0x01000305);
	state->perf++;
	return 1;
}

static int accept_test(const uint32_t *request, size_t words, void *user)
{
	struct mock_state *state = user;
	assert(words == 2 && request[1] == 0);
	state->test++;
	return 1;
}

int main(void)
{
	uint32_t region[4096] = { 0 };
	const uint32_t iova = 0x60000000;
	region[1] = (6 + 3 * 12) * 4;
	region[2] = 6;
	region[3] = 12;
	region[4] = region[5] = 3;
	for (uint32_t i = 0; i < 3; i++) {
		uint32_t *h = region + 6 + i * 12;
		h[0] = 1;
		h[1] = iova + (i + 1) * 4096;
		h[2] = 0xa00 + (i == 0 ? 0 : i == 1 ? 4 : 5);
		h[3] = 1024;
		h[6] = h[7] = h[8] = 1;
	}
	assert(sunfish_mainline_hfi_service(region, 4096, iova, accept, 0) ==
	       SUNFISH_KGSL_HFI_EMPTY);
	region[1024] = 0x1234;
	region[6 + 11] = 1;
	assert(sunfish_mainline_hfi_service(region, 4096, iova, defer, 0) ==
	       SUNFISH_KGSL_HFI_BACKEND_MISSING);
	assert(region[6 + 10] == 0 && region[6 + 12 + 11] == 0);
	assert(sunfish_mainline_hfi_service(region, 4096, iova, accept, 0) ==
	       SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(region[6 + 10] == 1 && region[6 + 12 + 11] == 1);
	assert(region[2048] == 0x5678);
	region[1] = 42; /* mainline uses byte count, not KGSL word count */
	assert(sunfish_mainline_hfi_service(region, 4096, iova, accept, 0) ==
	       SUNFISH_KGSL_HFI_MALFORMED);
	region[1] = 168;
	region[6 + 2 * 12 + 2] ^= 1;
	assert(sunfish_mainline_hfi_service(region, 4096, iova, accept, 0) ==
	       SUNFISH_KGSL_HFI_MALFORMED);

	/* Exercise the independent HFI v1 endpoint through mainline's rings. */
	region[6 + 2 * 12 + 2] ^= 1;
	region[6 + 10] = region[6 + 11] = 0;
	region[6 + 12 + 10] = region[6 + 12 + 11] = 0;
	region[1024] = 0x00100500; /* INIT, seq 1, five words */
	region[1025] = 0;
	region[1026] = 0x30000;
	region[1027] = 16384;
	region[1028] = 1;
	region[6 + 11] = 5;
	assert(sunfish_mainline_hfi_service(region, 4096, iova,
		       sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(region[6 + 10] == 5 && region[6 + 12 + 11] == 3);
	assert(region[2048] == 0x0012037e);
	assert(region[2049] == 0x00100500 && region[2050] == 0);
	region[1029] = 0x00200201; /* FW_VERSION, seq 2 */
	region[1030] = 0x100a0000;
	region[6 + 11] = 7;
	assert(sunfish_mainline_hfi_service(region, 4096, iova,
		       sunfish_hfi_v1_endpoint, 0) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(region[6 + 10] == 7 && region[6 + 12 + 11] == 7);
	assert(region[2051] == 0x0022047e);
	assert(region[2052] == 0x00200201);
	assert(region[2054] == 0x10000000);

	/* Complete the checked-in mainline A618 HFI v1 startup order. */
	struct mock_state state = { 0 };
	struct sunfish_hfi_backend backend = {
		.apply_perf = accept_perf,
		.apply_bw = accept_mainline_bw,
		.apply_test = accept_test,
		.user = &state,
	};
	memcpy(region + 1024 + 7, pixel_perf_words, sizeof(pixel_perf_words));
	region[6 + 11] = 50;
	assert(sunfish_mainline_hfi_service(region, 4096, iova,
		       sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.perf == 1 && backend.perf_ready == 1);
	assert(region[6 + 10] == 50 && region[6 + 12 + 11] == 10);

	/* The checked-in mainline A618 driver sends one BW row and one CNOC. */
	uint32_t *bw = region + 1024 + 50;
	memset(bw, 0, 160 * sizeof(*bw));
	bw[0] = 0x0040a003;
	bw[1] = bw[2] = bw[4] = bw[5] = 1;
	bw[3] = 3;
	bw[6] = 0x5007c;
	bw[12] = 0x40000000;
	bw[18] = 0x60000001;
	bw[24] = 0x50000;
	bw[25] = 0x5003c;
	bw[26] = 0x5000c;
	bw[32] = bw[33] = bw[34] = 0x40000000;
	region[6 + 11] = 210;
	assert(sunfish_mainline_hfi_service(region, 4096, iova,
		       sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.bw == 1 && backend.bw_ready == 1);
	assert(region[6 + 10] == 210 && region[6 + 12 + 11] == 13);
	bw[6] ^= 1;
	region[6 + 10] = 50;
	region[6 + 12 + 11] = 10;
	assert(sunfish_mainline_hfi_service(region, 4096, iova,
		       sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_ENDPOINT_ERROR);
	assert(state.bw == 1 && region[6 + 10] == 50);
	region[6 + 10] = 210;
	region[6 + 12 + 11] = 13;
	region[1024 + 210] = 0x00500205;
	region[1024 + 211] = 0;
	region[6 + 11] = 212;
	assert(sunfish_mainline_hfi_service(region, 4096, iova,
		       sunfish_hfi_v1_endpoint, &backend) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(state.test == 1 && region[6 + 10] == 212);
	return 0;
}
