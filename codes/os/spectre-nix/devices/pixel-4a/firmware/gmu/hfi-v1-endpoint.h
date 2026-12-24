/* SPDX-License-Identifier: MIT */
#ifndef SUNFISH_HFI_V1_ENDPOINT_H
#define SUNFISH_HFI_V1_ENDPOINT_H

#include "kgsl-hfi-layout.h"

typedef int (*sunfish_hfi_apply)(const uint32_t *request, size_t words,
				 void *user);

struct sunfish_hfi_opp {
	uint32_t vote;
	uint32_t freq_khz;
};

struct sunfish_hfi_perf_plan {
	uint32_t gx_levels;
	uint32_t cx_levels;
	struct sunfish_hfi_opp gx[16];
	struct sunfish_hfi_opp cx[4];
};

typedef int (*sunfish_hfi_apply_perf)(const struct sunfish_hfi_perf_plan *plan,
				     void *user);

/* Fixed Sunfish RPMh TCS command sets decoded from HFI BW_VOTE_TBL. */
struct sunfish_hfi_bw_plan {
	uint32_t levels;
	uint32_t cnoc_wait_mask;
	uint32_t ddr_wait_mask;
	uint32_t cnoc_addr[2];
	uint32_t cnoc_data[2][2];
	uint32_t ddr_addr[3];
	uint32_t ddr_data[16][3];
};

typedef int (*sunfish_hfi_apply_bw)(const struct sunfish_hfi_bw_plan *plan,
				   void *user);

/* A bounded runtime vote selected from previously accepted HFI tables. */
struct sunfish_hfi_dcvs_vote {
	uint32_t freq_index;
	uint32_t bw_index;
	uint32_t gx_arc_vote;
	uint32_t gfx_vlvl;
	uint32_t mx_vlvl;
	uint32_t ddr_data[3];
};

typedef int (*sunfish_hfi_apply_dcvs)(const struct sunfish_hfi_dcvs_vote *vote,
				     void *user);

struct sunfish_hfi_backend {
	sunfish_hfi_apply_perf apply_perf;
	sunfish_hfi_apply_bw apply_bw;
	sunfish_hfi_apply_dcvs apply_dcvs;
	sunfish_hfi_apply apply_test;
	void *user;
	struct sunfish_hfi_perf_plan active_perf;
	struct sunfish_hfi_bw_plan active_bw;
	uint32_t perf_ready;
	uint32_t bw_ready;
};

enum sunfish_kgsl_hfi_result sunfish_hfi_v1_endpoint(
	struct sunfish_hfi_ring *commands, struct sunfish_hfi_ring *responses,
	void *context);

/* Decode the Sunfish AP's DCVS register payload after its OOB request.
 * This does not acknowledge the OOB request or write DCVS_RETURN. */
enum sunfish_kgsl_hfi_result sunfish_gmu_dcvs_register_request(
	struct sunfish_hfi_backend *backend, uint32_t ack_option,
	uint32_t perf_setting, uint32_t bw_setting);

/* A618/A615-family AP OOB encoding. A caller must write the return register
 * and publish the ACK bit only after this returns RESPONSE_READY. */
enum sunfish_kgsl_hfi_result sunfish_gmu_dcvs_oob_request(
	struct sunfish_hfi_backend *backend, uint32_t raw_host_interrupts,
	uint32_t ack_option, uint32_t perf_setting, uint32_t bw_setting,
	uint32_t *host_ack_bit, uint32_t *return_value);

#endif
