/* SPDX-License-Identifier: MIT */
#include "mainline-hfi-layout.h"

#include <limits.h>

enum {
	TABLE_HEADER_WORDS = 6,
	QUEUE_HEADER_WORDS = 12,
	QUEUE_COUNT = 3,
	QUEUE_WORDS = 1024,
	REGION_WORDS = 4 * QUEUE_WORDS,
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

/* Linux a6xx_hfi_init() uses a byte count for table->size, unlike KGSL. */
enum sunfish_kgsl_hfi_result sunfish_mainline_hfi_service(
	uint32_t *region, size_t region_words, uint32_t iova,
	sunfish_hfi_endpoint endpoint, void *context)
{
	static const uint32_t types[QUEUE_COUNT] = { 0xa00, 0xa04, 0xa05 };
	struct sunfish_hfi_ring rings[QUEUE_COUNT];
	uint32_t *headers[QUEUE_COUNT];

	if (!region || !endpoint || region_words < REGION_WORDS ||
	    (iova & 0xfffu) || iova > UINT32_MAX - REGION_WORDS * 4u ||
	    region[0] != 0 ||
	    region[1] != (TABLE_HEADER_WORDS + QUEUE_COUNT * QUEUE_HEADER_WORDS) * 4u ||
	    region[2] != TABLE_HEADER_WORDS || region[3] != QUEUE_HEADER_WORDS ||
	    region[4] != QUEUE_COUNT || region[5] != QUEUE_COUNT)
		return SUNFISH_KGSL_HFI_MALFORMED;

	for (size_t i = 0; i < QUEUE_COUNT; i++) {
		uint32_t *h = region + TABLE_HEADER_WORDS + i * QUEUE_HEADER_WORDS;
		uint32_t start = iova + (i + 1) * 4096u;

		if (h[STATUS] != 1 || h[START_ADDR] != start ||
		    h[TYPE] != types[i] || h[QUEUE_SIZE] != QUEUE_WORDS ||
		    h[MSG_SIZE] != 0 || h[RX_WM] != 1 || h[TX_WM] != 1 ||
		    h[RX_REQ] != 1 || h[TX_REQ] != 0)
			return SUNFISH_KGSL_HFI_MALFORMED;
		headers[i] = h;
		rings[i] = (struct sunfish_hfi_ring) {
			.data = region + (i + 1) * QUEUE_WORDS,
			.size = QUEUE_WORDS,
			.read_index = __atomic_load_n(&h[READ_INDEX], __ATOMIC_ACQUIRE),
			.write_index = __atomic_load_n(&h[WRITE_INDEX], __ATOMIC_ACQUIRE),
		};
		if (rings[i].read_index >= QUEUE_WORDS ||
		    rings[i].write_index >= QUEUE_WORDS)
			return SUNFISH_KGSL_HFI_MALFORMED;
	}
	if (rings[0].read_index == rings[0].write_index)
		return SUNFISH_KGSL_HFI_EMPTY;

	enum sunfish_kgsl_hfi_result result = endpoint(&rings[0], &rings[1], context);
	if (result == SUNFISH_KGSL_HFI_RESPONSE_READY) {
		if (rings[0].read_index >= QUEUE_WORDS ||
		    rings[1].write_index >= QUEUE_WORDS)
			return SUNFISH_KGSL_HFI_ENDPOINT_ERROR;
		__atomic_store_n(&headers[0][READ_INDEX], rings[0].read_index,
				 __ATOMIC_RELEASE);
		__atomic_store_n(&headers[1][WRITE_INDEX], rings[1].write_index,
				 __ATOMIC_RELEASE);
	}
	return result;
}
