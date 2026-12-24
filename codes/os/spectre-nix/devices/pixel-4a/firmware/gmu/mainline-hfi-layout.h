/* SPDX-License-Identifier: MIT */
#ifndef SUNFISH_MAINLINE_HFI_LAYOUT_H
#define SUNFISH_MAINLINE_HFI_LAYOUT_H

#include "kgsl-hfi-layout.h"

enum sunfish_kgsl_hfi_result sunfish_mainline_hfi_service(
	uint32_t *region, size_t region_words, uint32_t iova,
	sunfish_hfi_endpoint endpoint, void *context);

#endif
