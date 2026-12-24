/* SPDX-License-Identifier: MIT */
#include "kgsl-hfi-layout.h"

#include <limits.h>

enum {
	TABLE_HEADER_WORDS = 6,
	QUEUE_HEADER_WORDS = 12,
	QUEUE_COUNT = 4,
	TABLE_WORDS = TABLE_HEADER_WORDS + QUEUE_COUNT * QUEUE_HEADER_WORDS,
	ALIGNED_TABLE_WORDS = 56,
	QUEUE_WORDS = 1024,
	REGION_WORDS = ALIGNED_TABLE_WORDS + QUEUE_COUNT * QUEUE_WORDS,
	STATUS = 0,
	START_ADDR = 1,
	TYPE = 2,
	QUEUE_SIZE = 3,
	MSG_SIZE = 4,
	RX_WM = 6,
	TX_WM = 7,
	RX_REQ = 8,
	TX_REQ = 9,
	READ_INDEX = 10,
	WRITE_INDEX = 11,
};

static int ring_valid(const struct sunfish_hfi_ring *ring)
{
	return ring->read_index < ring->size && ring->write_index < ring->size;
}

/*
 * Validate and serve the legacy four-queue layout created by KGSL hfi_init()
 * for the Pixel 4a's A618. Descriptor fields are checked before any endpoint
 * sees shared memory. Only the command read index and message write index may
 * be published, and only after the endpoint reports a complete response.
 */
enum sunfish_kgsl_hfi_result sunfish_kgsl_hfi_service(
	uint32_t *region, size_t region_words, uint32_t iova,
	sunfish_hfi_endpoint endpoint, void *context)
{
	static const uint32_t types[QUEUE_COUNT] = {
		0x00000a00, /* command: legacy id 0, priority 10 */
		0x00000a04, /* message: legacy id 4, priority 10 */
		0x00002805, /* debug: legacy id 5, priority 40 */
		0x00001401, /* dispatch: legacy id 1, priority 20 */
	};
	static const uint32_t statuses[QUEUE_COUNT] = { 1, 1, 1, 0 };
	struct sunfish_hfi_ring rings[QUEUE_COUNT];
	uint32_t *headers[QUEUE_COUNT];
	const size_t bytes = REGION_WORDS * sizeof(uint32_t);

	if (!region || !endpoint || region_words < REGION_WORDS ||
	    (iova & 15u) != 0 || iova > UINT32_MAX - (bytes - 1) ||
	    region[0] != 0 || region[1] != TABLE_WORDS ||
	    region[2] != TABLE_HEADER_WORDS ||
	    region[3] != QUEUE_HEADER_WORDS ||
	    region[4] != QUEUE_COUNT || region[5] != QUEUE_COUNT)
		return SUNFISH_KGSL_HFI_MALFORMED;

	for (size_t i = 0; i < QUEUE_COUNT; i++) {
		uint32_t *header = region + TABLE_HEADER_WORDS + i * QUEUE_HEADER_WORDS;
		const uint32_t start = iova +
			(ALIGNED_TABLE_WORDS + i * QUEUE_WORDS) * sizeof(uint32_t);

		if (header[STATUS] != statuses[i] || header[START_ADDR] != start ||
		    header[TYPE] != types[i] || header[QUEUE_SIZE] != QUEUE_WORDS ||
		    header[MSG_SIZE] != 0 || header[RX_WM] != 1 ||
		    header[TX_WM] != 1 || header[RX_REQ] != 1 ||
		    header[TX_REQ] != 0)
			return SUNFISH_KGSL_HFI_MALFORMED;

		headers[i] = header;
		rings[i] = (struct sunfish_hfi_ring) {
			.data = region + ALIGNED_TABLE_WORDS + i * QUEUE_WORDS,
			.size = QUEUE_WORDS,
			.read_index = __atomic_load_n(&header[READ_INDEX], __ATOMIC_ACQUIRE),
			.write_index = __atomic_load_n(&header[WRITE_INDEX], __ATOMIC_ACQUIRE),
		};
		if (!ring_valid(&rings[i]))
			return SUNFISH_KGSL_HFI_MALFORMED;
	}

	if (rings[0].read_index == rings[0].write_index)
		return SUNFISH_KGSL_HFI_EMPTY;

	enum sunfish_kgsl_hfi_result result = endpoint(&rings[0], &rings[1], context);
	if (result == SUNFISH_KGSL_HFI_RESPONSE_READY) {
		if (!ring_valid(&rings[0]) || !ring_valid(&rings[1]))
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		__atomic_store_n(&headers[0][READ_INDEX], rings[0].read_index,
				 __ATOMIC_RELEASE);
		__atomic_store_n(&headers[1][WRITE_INDEX], rings[1].write_index,
				 __ATOMIC_RELEASE);
	}
	return result;
}
