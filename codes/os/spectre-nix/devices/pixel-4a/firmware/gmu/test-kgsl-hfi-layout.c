/* SPDX-License-Identifier: MIT */
#include "kgsl-hfi-layout.c"

#include <assert.h>
#include <string.h>

enum { TEST_REGION_WORDS = 56 + 4 * 1024 };

static void init_layout(uint32_t *region, uint32_t iova)
{
	static const uint32_t types[] = { 0xa00, 0xa04, 0x2805, 0x1401 };
	memset(region, 0, TEST_REGION_WORDS * sizeof(*region));
	region[1] = 54;
	region[2] = 6;
	region[3] = 12;
	region[4] = region[5] = 4;
	for (size_t i = 0; i < 4; i++) {
		uint32_t *header = region + 6 + 12 * i;
		header[0] = i == 3 ? 0 : 1;
		header[1] = iova + (56 + i * 1024) * 4;
		header[2] = types[i];
		header[3] = 1024;
		header[6] = header[7] = header[8] = 1;
	}
}

static enum sunfish_kgsl_hfi_result reply_once(
	struct sunfish_hfi_ring *command, struct sunfish_hfi_ring *response,
	void *context)
{
	uint32_t expected = *(uint32_t *)context;
	assert(command->data[command->read_index] == expected);
	response->data[response->write_index] = expected ^ 0xffffffffu;
	command->read_index = (command->read_index + 1) % command->size;
	response->write_index = (response->write_index + 1) % response->size;
	return SUNFISH_KGSL_HFI_RESPONSE_READY;
}

int main(void)
{
	uint32_t region[TEST_REGION_WORDS];
	const uint32_t iova = 0x20000;
	uint32_t request = 0x00200201;
	init_layout(region, iova);

	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		reply_once, &request) == SUNFISH_KGSL_HFI_EMPTY);
	region[56] = request;
	region[6 + 11] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		reply_once, &request) == SUNFISH_KGSL_HFI_RESPONSE_READY);
	assert(region[6 + 10] == 1);
	assert(region[6 + 12 + 11] == 1);
	assert(region[56 + 1024] == (request ^ 0xffffffffu));

	/* A descriptor mutation is rejected without publishing indices. */
	region[6 + 2] = 0xa01;
	region[6 + 11] = 2;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		reply_once, &request) == SUNFISH_KGSL_HFI_MALFORMED);
	assert(region[6 + 10] == 1 && region[6 + 12 + 11] == 1);
	region[6 + 2] = 0xa00;

	region[6 + 12 + 3] = 1023;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		reply_once, &request) == SUNFISH_KGSL_HFI_MALFORMED);
	region[6 + 12 + 3] = 1024;
	region[6 + 12 + 4] = 1;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, iova,
		reply_once, &request) == SUNFISH_KGSL_HFI_MALFORMED);
	region[6 + 12 + 4] = 0;
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS - 1, iova,
		reply_once, &request) == SUNFISH_KGSL_HFI_MALFORMED);
	assert(sunfish_kgsl_hfi_service(region, TEST_REGION_WORDS, 0xfffffff0,
		reply_once, &request) == SUNFISH_KGSL_HFI_MALFORMED);
}
