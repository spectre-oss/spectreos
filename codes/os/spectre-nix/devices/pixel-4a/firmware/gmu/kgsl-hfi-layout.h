/* SPDX-License-Identifier: MIT */
#ifndef SUNFISH_KGSL_HFI_LAYOUT_H
#define SUNFISH_KGSL_HFI_LAYOUT_H

#include <stddef.h>
#include <stdint.h>

enum sunfish_kgsl_hfi_result {
	SUNFISH_KGSL_HFI_MALFORMED,
	SUNFISH_KGSL_HFI_EMPTY,
	SUNFISH_KGSL_HFI_RESPONSE_READY,
	SUNFISH_KGSL_HFI_ENDPOINT_ERROR,
	SUNFISH_KGSL_HFI_BACKEND_MISSING,
};

struct sunfish_hfi_ring {
	uint32_t *data;
	size_t size;
	size_t read_index;
	size_t write_index;
};

typedef enum sunfish_kgsl_hfi_result (*sunfish_hfi_endpoint)(
	struct sunfish_hfi_ring *commands, struct sunfish_hfi_ring *responses,
	void *context);

enum sunfish_kgsl_hfi_result sunfish_kgsl_hfi_service(
	uint32_t *region, size_t region_words, uint32_t iova,
	sunfish_hfi_endpoint endpoint, void *context);

#endif
