/* SPDX-License-Identifier: MIT */
#include "hfi-v1-endpoint.h"

#include <stdint.h>

enum {
	HFI_INIT = 0,
	HFI_FW_VERSION = 1,
	HFI_BW_TABLE = 3,
	HFI_PERF_TABLE = 4,
	HFI_TEST = 5,
	HFI_DCVS = 30,
	HFI_ACK = 126,
	HFI_V1_ACK_TYPE = 2,
	MAX_REQUEST_WORDS = 160,
	PERF_WORDS = 43,
	BW_WORDS = 160,
	MAX_GX_LEVELS = 16,
	MAX_CX_LEVELS = 4,
	MAX_CNOC_COMMANDS = 6,
	MAX_DDR_COMMANDS = 8,
	BW_CNOC_ADDR_OFFSET = 6,
	BW_CNOC_DATA_OFFSET = 12,
	BW_CNOC_ROW_WORDS = 6,
	BW_DDR_ADDR_OFFSET = 24,
	BW_ROW_OFFSET = 32,
	BW_ROW_WORDS = 8,
	MAX_BW_LEVELS = MAX_GX_LEVELS,
	INVALID_DCVS_INDEX = 255,
};

static const uint16_t pixel_mx_vlvl[] = { 0, 16, 192, 320, 384 };

static int fill_arc_levels(struct sunfish_hfi_dcvs_vote *vote)
{
	uint32_t dependent_index = (vote->gx_arc_vote >> 8) & 0xff;

	if (vote->freq_index == INVALID_DCVS_INDEX) {
		vote->gfx_vlvl = 0;
		vote->mx_vlvl = 0;
		return 1;
	}
	if (dependent_index >= sizeof(pixel_mx_vlvl) / sizeof(pixel_mx_vlvl[0]))
		return 0;
	vote->gfx_vlvl = vote->gx_arc_vote >> 16;
	vote->mx_vlvl = pixel_mx_vlvl[dependent_index];
	return vote->mx_vlvl >= vote->gfx_vlvl;
}

static void save_perf(struct sunfish_hfi_backend *backend,
		      const struct sunfish_hfi_perf_plan *plan)
{
	backend->active_perf.gx_levels = plan->gx_levels;
	backend->active_perf.cx_levels = plan->cx_levels;
	for (size_t i = 0; i < MAX_GX_LEVELS; i++)
		backend->active_perf.gx[i] = plan->gx[i];
	for (size_t i = 0; i < MAX_CX_LEVELS; i++)
		backend->active_perf.cx[i] = plan->cx[i];
	backend->perf_ready = 1;
}

static void save_bw(struct sunfish_hfi_backend *backend,
		    const struct sunfish_hfi_bw_plan *plan)
{
	backend->active_bw.levels = plan->levels;
	backend->active_bw.cnoc_wait_mask = plan->cnoc_wait_mask;
	backend->active_bw.ddr_wait_mask = plan->ddr_wait_mask;
	for (size_t i = 0; i < 2; i++) {
		backend->active_bw.cnoc_addr[i] = plan->cnoc_addr[i];
		for (size_t j = 0; j < 2; j++)
			backend->active_bw.cnoc_data[i][j] = plan->cnoc_data[i][j];
	}
	for (size_t i = 0; i < 3; i++)
		backend->active_bw.ddr_addr[i] = plan->ddr_addr[i];
	for (size_t i = 0; i < MAX_BW_LEVELS; i++)
		for (size_t j = 0; j < 3; j++)
			backend->active_bw.ddr_data[i][j] = plan->ddr_data[i][j];
	backend->bw_ready = 1;
}

enum sunfish_kgsl_hfi_result sunfish_gmu_dcvs_register_request(
	struct sunfish_hfi_backend *backend, uint32_t ack_option,
	uint32_t perf_setting, uint32_t bw_setting)
{
	/* KGSL encodes CLKSET_OPTION_ATLEAST in bits 31:28 and repeats the
	 * bandwidth index in both 12-bit halves. A value of 255 means skip. */
	uint32_t freq = perf_setting & 0xff;
	uint32_t bw = bw_setting & 0xfff;
	struct sunfish_hfi_dcvs_vote vote;

	if (ack_option != 0 || (perf_setting & ~0xf00000ffu) != 0 ||
	    (perf_setting >> 28) != 3 || (bw_setting >> 24) != 0 ||
	    ((bw_setting >> 12) & 0xfff) != bw ||
	    (freq == INVALID_DCVS_INDEX && bw == INVALID_DCVS_INDEX))
		return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	if (!backend || !backend->apply_dcvs)
		return SUNFISH_KGSL_HFI_BACKEND_MISSING;
	if (freq != INVALID_DCVS_INDEX) {
		if (!backend->perf_ready)
			return SUNFISH_KGSL_HFI_BACKEND_MISSING;
		if (freq == 0 || freq >= backend->active_perf.gx_levels)
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	}
	if (bw != INVALID_DCVS_INDEX) {
		if (!backend->bw_ready)
			return SUNFISH_KGSL_HFI_BACKEND_MISSING;
		if (bw >= backend->active_bw.levels)
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	}
	vote.freq_index = freq;
	vote.bw_index = bw;
	vote.gx_arc_vote = freq == INVALID_DCVS_INDEX ? 0 :
		backend->active_perf.gx[freq].vote;
	if (!fill_arc_levels(&vote))
		return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	for (size_t i = 0; i < 3; i++)
		vote.ddr_data[i] = bw == INVALID_DCVS_INDEX ? 0 :
			backend->active_bw.ddr_data[bw][i];
	return backend->apply_dcvs(&vote, backend->user) ?
		SUNFISH_KGSL_HFI_RESPONSE_READY : SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
}

enum sunfish_kgsl_hfi_result sunfish_gmu_dcvs_oob_request(
	struct sunfish_hfi_backend *backend, uint32_t raw_host_interrupts,
	uint32_t ack_option, uint32_t perf_setting, uint32_t bw_setting,
	uint32_t *host_ack_bit, uint32_t *return_value)
{
	const uint32_t dcvs_request_bit = 1u << 23; /* BIT(oob_dcvs + 16) */
	const uint32_t dcvs_ack_bit = 1u << 31; /* BIT(oob_dcvs + 24) */
	enum sunfish_kgsl_hfi_result result;

	if (!host_ack_bit || !return_value)
		return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	*host_ack_bit = 0;
	*return_value = 0;
	if (!(raw_host_interrupts & dcvs_request_bit))
		return SUNFISH_KGSL_HFI_EMPTY;
	result = sunfish_gmu_dcvs_register_request(backend, ack_option,
		perf_setting, bw_setting);
	if (result == SUNFISH_KGSL_HFI_RESPONSE_READY)
		*host_ack_bit = dcvs_ack_bit;
	return result;
}

static int valid_levels(const uint32_t *pairs, size_t count, size_t limit)
{
	if (count == 0 || count > limit || pairs[1] != 0)
		return 0;
	for (size_t i = 1; i < count; i++)
		if (pairs[2 * i + 1] <= pairs[2 * i - 1])
			return 0;
	for (size_t i = 2 * count; i < 2 * limit; i++)
		if (pairs[i] != 0)
			return 0;
	return 1;
}

static int zero_words(const uint32_t *words, size_t count)
{
	for (size_t i = 0; i < count; i++)
		if (words[i] != 0)
			return 0;
	return 1;
}

static int valid_arc_levels(const uint32_t *pairs, size_t count,
			    const uint16_t *primary, size_t primary_count,
			    const uint16_t *dependent, size_t dependent_count)
{
	for (size_t i = 0; i < count; i++) {
		uint32_t vote = pairs[2 * i];
		uint32_t pri = vote & 0xff;
		uint32_t sec = (vote >> 8) & 0xff;
		uint32_t level = vote >> 16;
		if (pri >= primary_count || sec >= dependent_count ||
		    primary[pri] != level || dependent[sec] < level)
			return 0;
		for (size_t j = 0; j < sec; j++)
			if (dependent[j] >= level)
				return 0;
	}
	return 1;
}

static int decode_perf(const uint32_t *request, size_t words,
		       struct sunfish_hfi_perf_plan *plan)
{
	/* 16-bit VLVL tables observed in this Pixel's command database. */
	static const uint16_t gfx[] = {0, 16, 64, 128, 192, 256, 320, 384, 416};
	static const uint16_t cx[] = {0, 16, 64, 128, 192, 256, 384};
	const uint16_t *mx = pixel_mx_vlvl;
	if (words != PERF_WORDS ||
	    !valid_levels(request + 3, request[1], MAX_GX_LEVELS) ||
	    !valid_levels(request + 3 + 2 * MAX_GX_LEVELS,
			  request[2], MAX_CX_LEVELS) ||
	    !valid_arc_levels(request + 3, request[1], gfx,
			     sizeof(gfx) / sizeof(*gfx), mx,
			     sizeof(pixel_mx_vlvl) / sizeof(*pixel_mx_vlvl)) ||
	    !valid_arc_levels(request + 3 + 2 * MAX_GX_LEVELS, request[2], cx,
			     sizeof(cx) / sizeof(*cx), mx,
			     sizeof(pixel_mx_vlvl) / sizeof(*pixel_mx_vlvl)))
		return 0;
	plan->gx_levels = request[1];
	plan->cx_levels = request[2];
	for (size_t i = 0; i < MAX_GX_LEVELS; i++) {
		plan->gx[i].vote = request[3 + 2 * i];
		plan->gx[i].freq_khz = request[4 + 2 * i];
	}
	for (size_t i = 0; i < MAX_CX_LEVELS; i++) {
		plan->cx[i].vote = request[3 + 2 * MAX_GX_LEVELS + 2 * i];
		plan->cx[i].freq_khz = request[4 + 2 * MAX_GX_LEVELS + 2 * i];
	}
	return 1;
}

static int decode_bw(const uint32_t *request, size_t words,
		     struct sunfish_hfi_bw_plan *plan)
{
	static const uint32_t cnoc_resources[2] = { 0x50034, 0x5007c };
	static const uint32_t ddr_resources[3] = { 0x50000, 0x5003c, 0x5000c };
	const int mainline_a618 = words == BW_WORDS &&
		request[1] == 1 && request[2] == 1;

	if (words != BW_WORDS || request[1] == 0 ||
	    request[1] > MAX_BW_LEVELS ||
	    request[2] > MAX_CNOC_COMMANDS ||
	    request[3] > MAX_DDR_COMMANDS)
		return 0;
	if ((request[4] >> request[2]) != 0 ||
	    (request[5] >> request[3]) != 0 ||
	    (!mainline_a618 && request[2] != 2) || request[3] != 3 ||
	    request[4] != 1 || request[5] != 1)
		return 0;
	for (size_t i = 0; i < request[2]; i++)
		if (request[6 + i] != cnoc_resources[mainline_a618 ? 1 : i])
			return 0;
	if (mainline_a618 &&
	    (request[12] != 0x40000000 || request[18] != 0x60000001 ||
	     request[32] != 0x40000000 || request[33] != 0x40000000 ||
	     request[34] != 0x40000000))
		return 0;
	for (size_t i = 0; i < 3; i++)
		if (request[24 + i] != ddr_resources[i])
			return 0;
	if (!zero_words(request + BW_CNOC_ADDR_OFFSET + request[2],
			MAX_CNOC_COMMANDS - request[2]) ||
	    !zero_words(request + BW_DDR_ADDR_OFFSET + request[3],
			MAX_DDR_COMMANDS - request[3]))
		return 0;
	for (size_t i = 0; i < 2; i++)
		if (!zero_words(request + BW_CNOC_DATA_OFFSET +
				BW_CNOC_ROW_WORDS * i + request[2],
				BW_CNOC_ROW_WORDS - request[2]))
			return 0;
	/* Each DDR vote row has eight slots; this Pixel uses the first three. */
	for (size_t i = 0; i < request[1]; i++)
		if (!zero_words(request + BW_ROW_OFFSET + BW_ROW_WORDS * i + request[3],
				BW_ROW_WORDS - request[3]))
			return 0;
	if (!zero_words(request + BW_ROW_OFFSET + BW_ROW_WORDS * request[1],
				BW_WORDS - BW_ROW_OFFSET - BW_ROW_WORDS * request[1]))
		return 0;
	plan->levels = request[1];
	plan->cnoc_wait_mask = request[4];
	plan->ddr_wait_mask = request[5];
	for (size_t i = 0; i < 2; i++) {
		plan->cnoc_addr[i] = request[BW_CNOC_ADDR_OFFSET + i];
		for (size_t j = 0; j < 2; j++)
			plan->cnoc_data[i][j] = request[BW_CNOC_DATA_OFFSET +
						BW_CNOC_ROW_WORDS * i + j];
	}
	for (size_t j = 0; j < 3; j++)
		plan->ddr_addr[j] = request[BW_DDR_ADDR_OFFSET + j];
	for (size_t i = 0; i < MAX_BW_LEVELS; i++)
		for (size_t j = 0; j < 3; j++)
			plan->ddr_data[i][j] = request[BW_ROW_OFFSET +
						BW_ROW_WORDS * i + j];
	return 1;
}

static size_t used(const struct sunfish_hfi_ring *ring)
{
	return ring->write_index >= ring->read_index ?
		ring->write_index - ring->read_index :
		ring->size - ring->read_index + ring->write_index;
}

static size_t next(size_t index, size_t size)
{
	return index + 1 == size ? 0 : index + 1;
}

/* Acknowledge table commands only after a validated hardware backend applies them. */
enum sunfish_kgsl_hfi_result sunfish_hfi_v1_endpoint(
	struct sunfish_hfi_ring *commands, struct sunfish_hfi_ring *responses,
	void *context)
{
	struct sunfish_hfi_backend *backend = context;
	if (!commands || !responses || commands->size < 2 || responses->size < 2 ||
	    commands->read_index >= commands->size ||
	    commands->write_index >= commands->size ||
	    responses->read_index >= responses->size ||
	    responses->write_index >= responses->size)
		return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;

	size_t pending = used(commands);
	if (pending == 0)
		return SUNFISH_KGSL_HFI_EMPTY;

	size_t read = commands->read_index;
	uint32_t request[MAX_REQUEST_WORDS];
	request[0] = commands->data[read];
	size_t words = (request[0] >> 8) & 0xff;
	uint32_t id = request[0] & 0xff;
	if (words == 0 || words > MAX_REQUEST_WORDS || words > pending ||
	    ((request[0] >> 16) & 0xf) != 0)
		return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	for (size_t i = 0; i < words; i++) {
		request[i] = commands->data[read];
		read = next(read, commands->size);
	}

	size_t reply_words;
	sunfish_hfi_apply apply = NULL;
	struct sunfish_hfi_perf_plan perf_plan;
	struct sunfish_hfi_bw_plan bw_plan;
	struct sunfish_hfi_dcvs_vote dcvs_vote;
	if (id == HFI_INIT) {
		if (words != 5 || request[1] != 0 || (request[2] & 4095u) != 0 ||
		    request[2] > UINT32_MAX - (16384u - 1) ||
		    request[3] != 16384 || request[4] > 1)
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		reply_words = 3;
	} else if (id == HFI_FW_VERSION) {
		if (words != 2 || (request[1] >> 28) != 1)
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		reply_words = 4;
	} else if (id == HFI_PERF_TABLE) {
		if (!decode_perf(request, words, &perf_plan))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		reply_words = 3;
	} else if (id == HFI_BW_TABLE) {
		if (!decode_bw(request, words, &bw_plan))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		reply_words = 3;
	} else if (id == HFI_TEST) {
		if (words != 2 || request[1] != 0)
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		apply = backend ? backend->apply_test : NULL;
		reply_words = 3;
	} else if (id == HFI_DCVS) {
		if (words != 4 || request[1] != 1 ||
		    (request[2] == INVALID_DCVS_INDEX &&
		     request[3] == INVALID_DCVS_INDEX))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		if (!backend || !backend->apply_dcvs)
			return SUNFISH_KGSL_HFI_BACKEND_MISSING;
		if (request[2] != INVALID_DCVS_INDEX) {
			if (!backend->perf_ready)
				return SUNFISH_KGSL_HFI_BACKEND_MISSING;
			if (request[2] == 0 ||
			    request[2] >= backend->active_perf.gx_levels)
				return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		}
		if (request[3] != INVALID_DCVS_INDEX) {
			if (!backend->bw_ready)
				return SUNFISH_KGSL_HFI_BACKEND_MISSING;
			if (request[3] >= backend->active_bw.levels)
				return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		}
		dcvs_vote.freq_index = request[2];
		dcvs_vote.bw_index = request[3];
		dcvs_vote.gx_arc_vote = request[2] == INVALID_DCVS_INDEX ? 0 :
			backend->active_perf.gx[request[2]].vote;
		if (!fill_arc_levels(&dcvs_vote))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		for (size_t i = 0; i < 3; i++)
			dcvs_vote.ddr_data[i] =
				request[3] == INVALID_DCVS_INDEX ? 0 :
				backend->active_bw.ddr_data[request[3]][i];
		reply_words = 3;
	} else {
		return SUNFISH_KGSL_HFI_BACKEND_MISSING;
	}

	if (responses->size - 1 - used(responses) < reply_words)
		return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	if (id == HFI_INIT && backend) {
		backend->perf_ready = 0;
		backend->bw_ready = 0;
	} else if (id == HFI_BW_TABLE) {
		if (!backend || !backend->apply_bw)
			return SUNFISH_KGSL_HFI_BACKEND_MISSING;
		if (!backend->apply_bw(&bw_plan, backend->user))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		save_bw(backend, &bw_plan);
	} else if (id == HFI_PERF_TABLE) {
		if (!backend || !backend->apply_perf)
			return SUNFISH_KGSL_HFI_BACKEND_MISSING;
		if (!backend->apply_perf(&perf_plan, backend->user))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		save_perf(backend, &perf_plan);
	} else if (id == HFI_DCVS) {
		if (!backend->apply_dcvs(&dcvs_vote, backend->user))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	} else if (id == HFI_TEST) {
		if (!apply)
			return SUNFISH_KGSL_HFI_BACKEND_MISSING;
		if (!apply(request, words, backend->user))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
	}

	uint32_t reply[4] = {
		(request[0] & 0xfff00000u) | (HFI_V1_ACK_TYPE << 16) |
			((uint32_t)reply_words << 8) | HFI_ACK,
		request[0],
		0,
		1u << 28,
	};
	size_t write = responses->write_index;
	for (size_t i = 0; i < reply_words; i++) {
		responses->data[write] = reply[i];
		write = next(write, responses->size);
	}
	commands->read_index = read;
	responses->write_index = write;
	return SUNFISH_KGSL_HFI_RESPONSE_READY;
}
