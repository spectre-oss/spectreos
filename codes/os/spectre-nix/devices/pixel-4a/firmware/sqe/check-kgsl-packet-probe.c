// SPDX-License-Identifier: MIT
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "emu.h"
#include "util.h"
#include "freedreno_pm4.h"

#define PROBE_MAX_DWORDS 2048

int gpuver;
static uintptr_t observed_gpu_write = UINTPTR_MAX;
static unsigned gpu_write_count;
void emu_main_prompt(struct emu *emu) { (void)emu; }
void emu_clear_state_change(struct emu *emu)
{
	if (emu->gpumem_written != UINTPTR_MAX) {
		observed_gpu_write = emu->gpumem_written;
		gpu_write_count++;
	}
	emu->gpumem_written = UINTPTR_MAX;
}
void emu_dump_state_change(struct emu *emu) { (void)emu; }

static bool load_probe(const char *path, uint32_t *image, struct emu *emu)
{
	FILE *file = fopen(path, "rb");
	if (!file)
		return false;
	size_t bytes = fread(image, 1, PROBE_MAX_DWORDS * sizeof(*image), file);
	int extra = fgetc(file);
	bool end = extra == EOF && feof(file) && !ferror(file);
	fclose(file);
	if (!end || bytes < 8 || bytes % 4 || image[0] != 0)
		return false;
	enum qrisc_fwid id = qrisc_get_fwid(image[1]);
	if (id != QRISC_A630 || qrisc_util_init(id, &gpuver, false))
		return false;
	*emu = (struct emu){
		.instrs = image + 1,
		.sizedwords = (unsigned)(bytes / 4) - 1,
		.fw_id = id,
		.quiet = true,
		.run_mode = true,
	};
	return true;
}

static bool queue_packet(struct emu *emu, unsigned opcode,
			 const uint32_t *data, unsigned count)
{
	if (!emu_queue_push(&emu->roq, pm4_pkt7_hdr(opcode, count)))
		return false;
	for (unsigned i = 0; i < count; i++)
		if (!emu_queue_push(&emu->roq, data[i]))
			return false;
	return true;
}

static bool queue_packet4(struct emu *emu, unsigned reg,
			  const uint32_t *data, unsigned count)
{
	if (!emu_queue_push(&emu->roq, pm4_pkt4_hdr(reg, count)))
		return false;
	for (unsigned i = 0; i < count; i++)
		if (!emu_queue_push(&emu->roq, data[i]))
			return false;
	return true;
}

static bool step_to(struct emu *emu, unsigned status)
{
	for (unsigned i = 0; i < 8192 && emu->gpr_regs.pc < emu->sizedwords; i++) {
		emu_step(emu);
		if (emu->gpr_regs.val[6] == 2)
			return status == 2;
		if (emu->gpr_regs.val[6] == 3)
			return status == 3;
		if (emu->waitin && emu->gpr_regs.val[6] == status)
			return true;
	}
	return false;
}

static bool check(const char *path, int bad_index, bool duplicate,
		  unsigned nop_count, unsigned whereami_count, bool bad_lock)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	struct emu_gpu_regs before = emu.gpu_regs;
	emu.gpumem_written = UINTPTR_MAX;
	emu.control_regs.val[1] = 0x1234;
	const uint64_t shadow_iova = UINT64_C(0x100003000);
	const uint64_t list_iova = UINT64_C(0xfca00000);
	const uint32_t list_fixture[6] = {
		0, 0, 0, 0x00380058, 0x0120, 0x55aa55aa,
	};
	memcpy(emu.gpumem + list_iova, list_fixture, sizeof(list_fixture));
	if (bad_lock)
		*(uint32_t *)(emu.gpumem + list_iova) = 1;
	uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		0xfca00000, 0, 0, 0,
	};
	if (bad_index >= 0)
		init[bad_index] ^= 1;
	bool okay = queue_packet(&emu, 0x48, init, 11) &&
		step_to(&emu, bad_index >= 0 || bad_lock ? 2 : 4);
	if (bad_index < 0 && !bad_lock) {
		okay &= emu.gpr_regs.val[0xb] == 1 &&
			emu.gpr_regs.val[8] == init[7] &&
			emu.gpr_regs.val[0xe] == list_fixture[3] &&
			emu.gpr_regs.val[5] == list_fixture[4] &&
			emu.gpr_regs.val[0xa] == list_fixture[5] &&
			emu.roq.count == 0;
		if (duplicate)
			okay &= queue_packet(&emu, 0x48, init, 11) &&
				step_to(&emu, 2);
		else if (whereami_count) {
			const uint32_t shadow[3] = {0x3000, 0x1, 0xdeadbeef};
			okay &= queue_packet(&emu, 0x62, shadow, whereami_count) &&
				step_to(&emu, whereami_count == 2 ? 5 : 2);
			if (whereami_count == 2)
				okay &= emu.gpr_regs.val[7] == shadow[0] &&
					emu.gpr_regs.val[0xc] == shadow[1] &&
					emu.gpr_regs.val[0xd] == 0x1234 &&
					emu.roq.count == 0 &&
					observed_gpu_write == shadow_iova &&
					gpu_write_count == 1 &&
					emu_mem_read_dword(&emu, shadow_iova) == 0x1234;
		} else {
			const uint32_t nop[3] = {0x25c4031a, 0x8739b2e0, 0x4e1bc122};
			okay &= queue_packet(&emu, 0x10, nop, nop_count) &&
				step_to(&emu, nop_count == 3 ? 2 : 1);
			if (nop_count != 3)
				okay &= emu.roq.count == 0 &&
					emu.gpr_regs.val[4] ==
					(nop_count == 1 ? nop[0] : (nop[0] ^ nop[1]));
		}
	}
	if (whereami_count != 2 || bad_index >= 0 || bad_lock)
		okay &= observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0;
	okay &= memcmp(emu.gpu_regs.val, before.val, sizeof(before.val)) == 0;
	printf("KGSL init changed ordinal %d, duplicate %u, NOP count %u, WHERE_AM_I count %u, bad lock %u: %s\n",
		bad_index, duplicate, nop_count, whereami_count, bad_lock,
		okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline(const char *path, int bad_index, bool duplicate,
			   bool whereami)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	emu.control_regs.val[1] = 0x2468;
	const uint32_t original[8] = {
		0x2f, 3, 0x20000000, 0, 0, 0, 0, 0,
	};
	uint32_t init[8];
	memcpy(init, original, sizeof(init));
	if (bad_index >= 0)
		init[bad_index] ^= 1;
	bool okay = queue_packet(&emu, 0x48, init, 8) &&
		step_to(&emu, bad_index >= 0 ? 2 : 4);
	if (bad_index < 0) {
		okay &= emu.gpr_regs.val[0xb] == 1 && emu.roq.count == 0;
		if (duplicate)
			okay &= queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 2);
		if (whereami) {
			const uint32_t shadow[2] = {0x4000, 0x1};
			const uint64_t iova = UINT64_C(0x100004000);
			okay &= queue_packet(&emu, 0x62, shadow, 2) &&
				step_to(&emu, 5) &&
				observed_gpu_write == iova && gpu_write_count == 1 &&
				emu_mem_read_dword(&emu, iova) == 0x2468;
		}
	}
	if (!whereami)
		okay &= observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0;
	printf("Mainline init changed ordinal %d, duplicate %u, WHERE_AM_I %u: %s\n",
		bad_index, duplicate, whereami, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_mem_write(const char *path, unsigned count,
				     bool after_init)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t init[8] = {
		0x2f, 3, 0x20000000, 0, 0, 0, 0, 0,
	};
	const uint64_t target = UINT64_C(0x100005000);
	const uint32_t payload[5] = {
		0x5000, 1, 0x12345678, 0x9abcdef0, 0x0fedcba9,
	};
	bool okay = true;
	if (after_init)
		okay &= queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	unsigned expected = after_init && (count == 3 || count == 5) ? 6 : 2;
	okay &= queue_packet(&emu, 0x3d, payload, count) &&
		step_to(&emu, expected);
	if (expected == 6) {
		unsigned values = count - 2;
		for (unsigned i = 0; i < values; i++)
			okay &= emu_mem_read_dword(&emu, target + 4 * i) ==
				payload[2 + i];
		okay &= gpu_write_count == values &&
			observed_gpu_write == target + 4 * (values - 1);
	} else {
		okay &= gpu_write_count == 0 &&
			observed_gpu_write == UINTPTR_MAX;
	}
	printf("Mainline CP_MEM_WRITE count %u, initialized %u: %s\n",
	       count, after_init, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_reg_to_mem(const char *path, unsigned reg,
				      bool valid_control, bool after_init)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t init[8] = {
		0x2f, 3, 0x20000000, 0, 0, 0, 0, 0,
	};
	const uint64_t target = UINT64_C(0x100006000);
	const uint32_t first = 0x12345678, second = 0x9abcdef0;
	if (reg < EMU_NUM_GPU_REGS - 1) {
		emu.gpu_regs.val[reg] = first;
		emu.gpu_regs.val[reg + 1] = second;
	}
	const uint32_t payload[3] = {
		(valid_control ? 0x40080000 : 0x40040000) | reg,
		0x6000, 1,
	};
	bool okay = true;
	if (after_init)
		okay &= queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	bool accept = after_init && valid_control &&
		(reg == 0x400 || reg == 0x982);
	okay &= queue_packet(&emu, 0x3e, payload, 3) &&
		step_to(&emu, accept ? 7 : 2);
	if (accept)
		okay &= emu_mem_read_dword(&emu, target) == first &&
			emu_mem_read_dword(&emu, target + 4) == second &&
			gpu_write_count == 2 && observed_gpu_write == target + 4;
	else
		okay &= gpu_write_count == 0 &&
			observed_gpu_write == UINTPTR_MAX;
	printf("Mainline CP_REG_TO_MEM reg 0x%x, control %u, initialized %u: %s\n",
	       reg, valid_control, after_init, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_scratch(const char *path, unsigned reg,
				   unsigned count, bool after_init)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	const uint32_t init[8] = {
		0x2f, 3, 0x20000000, 0, 0, 0, 0, 0,
	};
	const uint32_t payload[2] = {0x12345678, 0x9abcdef0};
	uint32_t prior = emu.gpu_regs.val[0x885];
	BITSET_DECLARE(before_written, EMU_NUM_GPU_REGS);
	bool okay = true;
	if (after_init)
		okay &= queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	memcpy(before_written, emu.gpu_regs.written, sizeof(before_written));
	bool accept = after_init && reg == 0x885 && count == 1;
	okay &= queue_packet4(&emu, reg, payload, count) &&
		step_to(&emu, accept ? 8 : 2);
	okay &= emu.gpu_regs.val[0x885] == (accept ? payload[0] : prior);
	unsigned writes = 0;
	for (unsigned index = 0; index < EMU_NUM_GPU_REGS; index++)
		if (BITSET_TEST(emu.gpu_regs.written, index) &&
		    !BITSET_TEST(before_written, index)) {
			writes++;
			okay &= accept && index == 0x885;
		}
	okay &= writes == (unsigned)accept;
	printf("Mainline scratch PKT4 reg 0x%x, count %u, initialized %u: %s\n",
	       reg, count, after_init, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_sram_init(const char *path, unsigned reg,
				     unsigned count, uint32_t value,
				     bool after_init)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t init[8] = {0x2f, 3, 0x20000000, 0, 0, 0, 0, 0};
	const uint32_t payload[2] = {value, 0x12345678};
	bool okay = true;
	if (after_init)
		okay &= queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	struct emu_gpu_regs before = emu.gpu_regs;
	bool accept = after_init && reg == 0x50e && count == 1 && value == 1;
	okay &= queue_packet4(&emu, reg, payload, count) &&
		step_to(&emu, accept ? 10 : 2);
	okay &= emu.gpu_regs.val[0x50e] == (accept ? 1 : before.val[0x50e]);
	unsigned writes = 0;
	for (unsigned index = 0; index < EMU_NUM_GPU_REGS; index++)
		if (BITSET_TEST(emu.gpu_regs.written, index) &&
		    !BITSET_TEST(before.written, index)) {
			writes++;
			okay &= accept && index == 0x50e;
		}
	okay &= writes == (unsigned)accept &&
		observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0;
	printf("Mainline SRAM init PKT4 reg 0x%x, count %u, value 0x%x, initialized %u: %s\n",
	       reg, count, value, after_init, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_event_rejection(const char *path, unsigned count,
					    uint32_t event_word)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t init[8] = {0x2f, 3, 0x20000000, 0, 0, 0, 0, 0};
	const uint32_t payload[4] = {
		event_word,
		0x4000, 0x1, 0x1234,
	};
	bool okay = queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	struct emu_gpu_regs before = emu.gpu_regs;
	okay &= queue_packet(&emu, 0x46, payload, count) && step_to(&emu, 2);
	okay &= emu.roq.count == count &&
		 observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0 &&
		 memcmp(emu.gpu_regs.val, before.val, sizeof(before.val)) == 0;
	printf("Mainline unsupported CP_EVENT_WRITE count %u word 0x%x rejected: %s\n",
	       count, event_word, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}


static bool check_ib_control_probe(const char *path, unsigned count,
				   uint32_t low, uint32_t high, uint32_t size,
				   unsigned level)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	emu.control_regs.val[0x54] = level;
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t payload[3] = {low, high, size};
	unsigned selected = level & 3;
	bool accept = count == 3 && !(low & 3) && high == 1 && selected <= 1 &&
		size >= 1 && size <= 0x1000 && low >= 0x6000 &&
		(uint64_t)low + (uint64_t)size * 4 <= 0xa000;
	bool okay = queue_packet(&emu, 0x3f, payload, count) &&
		step_to(&emu, accept ? 3 : 2);
	for (unsigned bank = 0; bank < 2; bank++) {
		unsigned base = bank ? 0x14 : 0x10;
		bool written = accept && bank == selected;
		okay &= emu.control_regs.val[base] == (written ? low : 0) &&
			emu.control_regs.val[base + 1] == (written ? high : 0) &&
			emu.control_regs.val[base + 2] == (written ? size : 0);
	}
	okay &= observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0;
	printf("IB control probe level %u count %u address %08x:%08x size %u: %s\n",
	       level, count, high, low, size, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool step_ib_nop(struct emu *emu)
{
	for (unsigned i = 0; i < 8192 && emu->gpr_regs.pc < emu->sizedwords; i++) {
		emu_step(emu);
		if (emu->gpr_regs.val[6] == 2)
			return false;
		if (emu->waitin && emu->gpr_regs.val[6] == 4)
			return true;
	}
	return false;
}

/* Minimal host-side IB fetch/return model missing from Mesa's emulator. */
static bool host_switch_to_ib(struct emu *emu, unsigned bank,
			      uint32_t *parent, unsigned parent_count)
{
	if (bank > 1 || parent_count > 0x100)
		return false;
	unsigned base = bank ? 0x14 : 0x10;
	uint64_t address = (uint64_t)emu->control_regs.val[base] |
		((uint64_t)emu->control_regs.val[base + 1] << 32);
	uint32_t count = emu->control_regs.val[base + 2];
	uint64_t end = address + (uint64_t)count * 4;
	if (emu->roq.count != parent_count || !count || count > 0x100 ||
		(address & 3) ||
		address < UINT64_C(0x100006000) ||
		end > UINT64_C(0x10000a000) || end < address)
		return false;
	for (unsigned i = 0; i < parent_count; i++)
		if (!emu_queue_pop(&emu->roq, &parent[i]))
			return false;
	for (uint32_t i = 0; i < count; i++)
		if (!emu_queue_push(&emu->roq,
				emu_mem_read_dword(emu, address + 4 * i)))
			return false;
	return true;
}

static bool check_ib_host_supplied_nested(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	const uint64_t target = UINT64_C(0x100006000);
	const uint32_t nested[2] = {pm4_pkt7_hdr(0x10, 1), 0x1234abcd};
	const uint32_t ib[3] = {0x6000, 1, 2};
	const uint32_t parent = 0x5678ef01;
	memcpy(emu.gpumem + target, nested, sizeof(nested));
	bool okay = queue_packet(&emu, 0x3f, ib, 3) &&
		queue_packet(&emu, 0x10, &parent, 1) && step_to(&emu, 3) &&
		emu.control_regs.val[0x10] == ib[0] &&
		emu.control_regs.val[0x11] == ib[1] &&
		emu.control_regs.val[0x12] == ib[2] &&
		emu.roq.count == 2;
	uint32_t saved_parent[2] = {0, 0};
	emu.control_regs.val[0x10] = 0x9ffc;
	okay &= !host_switch_to_ib(&emu, 0, saved_parent, 2) && emu.roq.count == 2;
	emu.control_regs.val[0x10] = ib[0];
	emu.control_regs.val[0x11] = 2;
	okay &= !host_switch_to_ib(&emu, 0, saved_parent, 2) && emu.roq.count == 2;
	emu.control_regs.val[0x11] = ib[1];
	okay &= host_switch_to_ib(&emu, 0, saved_parent, 2) &&
		step_ib_nop(&emu) && emu.gpr_regs.val[4] == nested[1] &&
		emu.roq.count == 0;
	okay &= saved_parent[0] == pm4_pkt7_hdr(0x10, 1) &&
		saved_parent[1] == parent &&
		emu_queue_push(&emu.roq, saved_parent[0]) &&
		emu_queue_push(&emu.roq, saved_parent[1]) &&
		step_ib_nop(&emu) && emu.gpr_regs.val[4] == parent &&
		emu.roq.count == 0;
	printf("IB1 host-modeled nested NOP before queued parent NOP: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool step_ib2_ready(struct emu *emu)
{
	for (unsigned i = 0; i < 8192 && emu->gpr_regs.pc < emu->sizedwords; i++) {
		emu_step(emu);
		if (emu->gpr_regs.val[6] == 2)
			return false;
		if (emu->waitin && emu->gpr_regs.val[6] == 3 &&
		    emu->control_regs.val[0x14] == 0x7000 &&
		    emu->control_regs.val[0x16] == 2)
			return true;
	}
	return false;
}

static bool restore_words(struct emu *emu, const uint32_t *words, unsigned count)
{
	for (unsigned i = 0; i < count; i++)
		if (!emu_queue_push(&emu->roq, words[i]))
			return false;
	return true;
}

static bool check_ib_two_levels(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	const uint64_t ib1_addr = UINT64_C(0x100006000);
	const uint64_t ib2_addr = UINT64_C(0x100007000);
	const uint32_t ib1_words[6] = {
		pm4_pkt7_hdr(0x3f, 3), 0x7000, 1, 2,
		pm4_pkt7_hdr(0x10, 1), 0x11111111,
	};
	const uint32_t ib2_words[2] = {pm4_pkt7_hdr(0x10, 1), 0x22222222};
	const uint32_t root_ib[3] = {0x6000, 1, 6};
	const uint32_t root_nop = 0x33333333;
	memcpy(emu.gpumem + ib1_addr, ib1_words, sizeof(ib1_words));
	memcpy(emu.gpumem + ib2_addr, ib2_words, sizeof(ib2_words));
	bool okay = queue_packet(&emu, 0x3f, root_ib, 3) &&
		queue_packet(&emu, 0x10, &root_nop, 1) &&
		step_to(&emu, 3) && emu.roq.count == 2;
	uint32_t root_tail[2] = {0, 0};
	okay &= host_switch_to_ib(&emu, 0, root_tail, 2) &&
		emu.roq.count == 6;
	/* Mesa does not update IB_LEVEL; the host model supplies level 1. */
	emu.control_regs.val[0x54] = 1;
	okay &= step_ib2_ready(&emu) && emu.roq.count == 2 &&
		emu.control_regs.val[0x15] == 1;
	uint32_t ib1_tail[2] = {0, 0};
	emu.control_regs.val[0x14] = 0x9ffc;
	okay &= !host_switch_to_ib(&emu, 1, ib1_tail, 2) &&
		emu.roq.count == 2;
	emu.control_regs.val[0x14] = 0x7000;
	emu.control_regs.val[0x15] = 2;
	okay &= !host_switch_to_ib(&emu, 1, ib1_tail, 2) &&
		emu.roq.count == 2;
	emu.control_regs.val[0x15] = 1;
	okay &= host_switch_to_ib(&emu, 1, ib1_tail, 2) &&
		step_ib_nop(&emu) && emu.gpr_regs.val[4] == 0x22222222 &&
		emu.roq.count == 0;
	emu.control_regs.val[0x54] = 1;
	okay &= restore_words(&emu, ib1_tail, 2) &&
		step_ib_nop(&emu) && emu.gpr_regs.val[4] == 0x11111111 &&
		emu.roq.count == 0;
	emu.control_regs.val[0x54] = 0;
	okay &= restore_words(&emu, root_tail, 2) &&
		step_ib_nop(&emu) && emu.gpr_regs.val[4] == root_nop &&
		emu.roq.count == 0;
	printf("IB1 to IB2 to IB1 to ring host-modeled order: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_wait_reg_mem(const char *path, int changed_word,
					uint32_t status, bool after_init)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	emu.gpu_regs.val[0x50f] = status;
	const uint32_t init[8] = {0x2f, 3, 0x20000000, 0, 0, 0, 0, 0};
	uint32_t payload[6] = {3, 0x50f, 0, 1, 1, 0};
	if (changed_word >= 0)
		payload[changed_word] ^= 1;
	bool okay = true;
	if (after_init)
		okay &= queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	struct emu_gpu_regs before = emu.gpu_regs;
	bool accept = after_init && changed_word < 0 && (status & 1);
	okay &= queue_packet(&emu, 0x3c, payload, 6) &&
		step_to(&emu, accept ? 9 : 2);
	okay &= observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0 &&
		memcmp(emu.gpu_regs.val, before.val, sizeof(before.val)) == 0;
	if (accept || (after_init && changed_word < 0))
		okay &= emu.roq.count == 0;
	printf("Mainline CP_WAIT_REG_MEM changed %d, status 0x%x, initialized %u: %s\n",
	       changed_word, status, after_init, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_wait_reg_mem_late(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	emu.gpu_regs.val[0x50f] = 0;
	const uint32_t init[8] = {0x2f, 3, 0x20000000, 0, 0, 0, 0, 0};
	const uint32_t sram_cmd[1] = {1};
	const uint32_t payload[6] = {3, 0x50f, 0, 1, 1, 0};
	bool okay = queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4) &&
		queue_packet4(&emu, 0x50e, sram_cmd, 1) && step_to(&emu, 10) &&
		emu.gpu_regs.val[0x50e] == 1 && emu.gpu_regs.val[0x50f] == 0 &&
		queue_packet(&emu, 0x3c, payload, 6);
	bool flipped = false, done = false;
	for (unsigned step = 0; okay && step < 2048; step++) {
		emu_step(&emu);
		if (!flipped && emu.gpr_regs.val[0xc] == 0x3e) {
			emu.gpu_regs.val[0x50f] = 1;
			flipped = true;
		}
		if (emu.waitin && emu.gpr_regs.val[6] == 9) {
			done = true;
			break;
		}
		if (emu.gpr_regs.val[6] == 2)
			break;
	}
	okay &= flipped && done && emu.roq.count == 0 &&
		emu.gpu_regs.val[0x50e] == 1 &&
		observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0;
	printf("Mainline SRAM init plus late CP_WAIT_REG_MEM status: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_mainline_unsupported_rejection(const char *path,
						  unsigned opcode, unsigned count)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t init[8] = {0x2f, 3, 0x20000000, 0, 0, 0, 0, 0};
	const uint32_t payload[6] = {0, 0x4000, 1, 0, 0, 0};
	bool okay = queue_packet(&emu, 0x48, init, 8) && step_to(&emu, 4);
	struct emu_gpu_regs before = emu.gpu_regs;
	okay &= queue_packet(&emu, opcode, payload, count) && step_to(&emu, 2);
	okay &= emu.roq.count == count &&
		 observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0 &&
		 memcmp(emu.gpu_regs.val, before.val, sizeof(before.val)) == 0;
	printf("Mainline unsupported opcode 0x%x count %u rejected: %s\n",
	       opcode, count, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_list_header(const char *path, uint32_t header, bool accept)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint64_t list_iova = UINT64_C(0xfca00000);
	const uint32_t list_fixture[6] = {0, 0, 0, header, 0x120, 0x55aa55aa};
	memcpy(emu.gpumem + list_iova, list_fixture, sizeof(list_fixture));
	const uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		(uint32_t)list_iova, 0, 0, 0,
	};
	bool okay = queue_packet(&emu, 0x48, init, 11) &&
		step_to(&emu, accept ? 4 : 2) &&
		emu.gpr_regs.val[0xe] == header &&
		(emu.gpr_regs.val[0xb] == 1) == accept &&
		(accept ? emu.gpr_regs.val[5] == list_fixture[4] :
			  emu.gpr_regs.val[5] == 0) &&
		observed_gpu_write == UINTPTR_MAX && gpu_write_count == 0;
	printf("KGSL register-list header 0x%08x (%s): %s\n", header,
	       accept ? "accept" : "reject", okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_lock_probe(const char *path, uint32_t header,
			     bool kmd_busy, bool bad_init, unsigned expected)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	struct emu_gpu_regs before = emu.gpu_regs;
	const uint64_t list_iova = UINT64_C(0xfca00000);
	const uint32_t list_fixture[6] = {
		0, kmd_busy, 0, header, 0x120, 0x55aa55aa,
	};
	memcpy(emu.gpumem + list_iova, list_fixture, sizeof(list_fixture));
	uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		(uint32_t)list_iova, 0, 0, 0,
	};
	if (bad_init)
		init[0] ^= 1;
	bool okay = queue_packet(&emu, 0x48, init, 11) &&
		step_to(&emu, expected) &&
		emu_mem_read_dword(&emu, list_iova) == 0 &&
		emu_mem_read_dword(&emu, list_iova + 4) == (uint32_t)kmd_busy &&
		emu_mem_read_dword(&emu, list_iova + 8) == (bad_init ? 0u : 1u) &&
		gpu_write_count == (bad_init ? 0u : 3u) &&
		memcmp(emu.gpu_regs.val, before.val, sizeof(before.val)) == 0;
	if (expected == 4)
		okay &= emu.gpr_regs.val[0xc] == list_fixture[4] &&
			emu.gpr_regs.val[0xd] == list_fixture[5];
	printf("KGSL QRisc lock: header 0x%08x, busy %u, bad init %u, status %u: %s\n",
	       header, kmd_busy, bad_init, expected, okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_lock_release_after_contention(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint64_t list_iova = UINT64_C(0xfca00000);
	const uint32_t list_fixture[6] = {
		0, 1, 0, 0, 0x120, 0x55aa55aa,
	};
	memcpy(emu.gpumem + list_iova, list_fixture, sizeof(list_fixture));
	const uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		(uint32_t)list_iova, 0, 0, 0,
	};
	bool okay = queue_packet(&emu, 0x48, init, 11);
	bool observed_wait = false;
	for (unsigned step = 0; okay && step < 2048; step++) {
		emu_step(&emu);
		if (emu.gpr_regs.val[7] == 63) {
			observed_wait = true;
			break;
		}
	}
	if (observed_wait) {
		const uint32_t free_flag = 0;
		const uint32_t valid_header = 0x00380058;
		memcpy(emu.gpumem + list_iova + 4, &free_flag, sizeof(free_flag));
		memcpy(emu.gpumem + list_iova + 12, &valid_header,
		       sizeof(valid_header));
	}
	okay &= observed_wait && step_to(&emu, 4) &&
		emu_mem_read_dword(&emu, list_iova) == 0 &&
		emu.gpr_regs.val[0xe] == 0x00380058 &&
		emu.gpr_regs.val[0xc] == list_fixture[4] &&
		emu.gpr_regs.val[0xd] == list_fixture[5] &&
		gpu_write_count == 3;
	printf("KGSL QRisc lock: peer release and header reread: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_lock_packet_sequence(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	emu.control_regs.val[1] = 0x1234;
	const uint64_t list_iova = UINT64_C(0xfca00000);
	const uint64_t shadow_iova = UINT64_C(0x100003000);
	const uint32_t list_fixture[6] = {
		0, 0, 0, 0x00380058, 0x120, 0x55aa55aa,
	};
	memcpy(emu.gpumem + list_iova, list_fixture, sizeof(list_fixture));
	const uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		(uint32_t)list_iova, 0, 0, 0,
	};
	const uint32_t nop = 0xcafe1234;
	const uint32_t shadow[2] = {0x3000, 1};
	bool okay = queue_packet(&emu, 0x48, init, 11) &&
		step_to(&emu, 4) && emu.gpr_regs.val[0xb] == 1 &&
		queue_packet(&emu, 0x10, &nop, 1) &&
		step_to(&emu, 1) && emu.gpr_regs.val[4] == nop &&
		queue_packet(&emu, 0x62, shadow, 2) &&
		step_to(&emu, 5) &&
		emu_mem_read_dword(&emu, shadow_iova) == 0x1234 &&
		observed_gpu_write == shadow_iova && gpu_write_count == 4 &&
		queue_packet(&emu, 0x48, init, 11) && step_to(&emu, 2) &&
		gpu_write_count == 4 &&
		emu_mem_read_dword(&emu, list_iova) == 0;
	printf("KGSL QRisc locked init, NOP, WHERE_AM_I, duplicate init: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_lock_preinit_whereami(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint32_t shadow[2] = {0x3000, 1};
	bool okay = queue_packet(&emu, 0x62, shadow, 2) &&
		step_to(&emu, 2) && gpu_write_count == 0;
	printf("KGSL QRisc pre-init WHERE_AM_I rejection: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_reglist_apply(const char *path, bool high_offset,
				bool bad_header)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	BITSET_DECLARE(before_written, EMU_NUM_GPU_REGS);
	memcpy(before_written, emu.gpu_regs.written, sizeof(before_written));
	observed_gpu_write = UINTPTR_MAX;
	gpu_write_count = 0;
	emu.gpumem_written = UINTPTR_MAX;
	const uint64_t list_iova = UINT64_C(0xfca00000);
	const uint32_t first_offset = high_offset ? 0x1b400 : 0x120;
	const uint32_t first_gpu_index = first_offset & 0xffff;
	const uint32_t list_fixture[8] = {
		0, 0, 0, bad_header ? 0 : 0x00020004,
		first_offset, 0x55aa55aa, 0x121, 0xaa55aa55,
	};
	memcpy(emu.gpumem + list_iova, list_fixture, sizeof(list_fixture));
	const uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		(uint32_t)list_iova, 0, 0, 0,
	};
	bool okay = queue_packet(&emu, 0x48, init, 11) &&
		step_to(&emu, bad_header ? 2 : 4) &&
		emu_mem_read_dword(&emu, list_iova) == 0 &&
		gpu_write_count == 3;
	unsigned writes = 0;
	for (unsigned index = 0; index < EMU_NUM_GPU_REGS; index++) {
		if (!BITSET_TEST(emu.gpu_regs.written, index) ||
		    BITSET_TEST(before_written, index))
			continue;
		writes++;
		okay &= !bad_header &&
			(index == first_gpu_index || index == 0x121);
	}
	if (bad_header)
		okay &= writes == 0;
	else
		okay &= writes == 2 &&
			emu.gpu_regs.val[first_gpu_index] == 0x55aa55aa &&
			emu.gpu_regs.val[0x121] == 0xaa55aa55;
	printf("KGSL QRisc bounded pair application: high offset %u, bad header %u, writes %u, first 0x%08x, second 0x%08x, flag %u: %s\n",
	       high_offset, bad_header, writes, emu.gpu_regs.val[first_gpu_index],
	       emu.gpu_regs.val[0x121], emu_mem_read_dword(&emu, list_iova),
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

static bool check_reglist_max_length(const char *path)
{
	uint32_t image[PROBE_MAX_DWORDS];
	struct emu emu;
	if (!load_probe(path, image, &emu))
		return false;
	emu_init(&emu);
	const uint64_t list_iova = UINT64_C(0xfca00000);
	uint32_t list_page[1024] = {0};
	list_page[3] = 0x03fc03fc;
	for (unsigned pair = 0; pair < 510; pair++) {
		list_page[4 + 2 * pair] = 0x120 + pair;
		list_page[5 + 2 * pair] = pair + 1;
	}
	memcpy(emu.gpumem + list_iova, list_page, sizeof(list_page));
	const uint32_t init[11] = {
		0x16f, 3, 0x20000000, 0, 0, 0, 2,
		(uint32_t)list_iova, 0, 0, 0,
	};
	bool okay = queue_packet(&emu, 0x48, init, 11) &&
		step_to(&emu, 4) &&
		emu_mem_read_dword(&emu, list_iova) == 0 &&
		emu.roq.count == 0;
	for (unsigned pair = 0; pair < 510; pair++)
		okay &= emu.gpu_regs.val[0x120 + pair] == pair + 1;
	printf("KGSL QRisc 510-pair page boundary: %s\n",
	       okay ? "pass" : "fail");
	emu_fini(&emu);
	return okay;
}

int main(int argc, char **argv)
{
	if (argc != 6)
		return EXIT_FAILURE;
	bool okay = check(argv[1], -1, false, 1, 0, false) &&
		check(argv[1], -1, false, 2, 0, false) &&
		check(argv[1], -1, false, 3, 0, false) &&
		check(argv[1], -1, true, 1, 0, false) &&
		check(argv[1], -1, false, 0, 1, false) &&
		check(argv[1], -1, false, 0, 2, false) &&
		check(argv[1], -1, false, 0, 3, false) &&
		check(argv[1], -1, false, 0, 0, true);
	for (int index = 0; index < 11; index++) {
		if (index == 7 || index == 8)
			continue; /* GPU address is intentionally dynamic. */
		okay &= check(argv[1], index, false, 1, 0, false);
	}
	const struct { uint32_t header; bool accept; } list_headers[] = {
		{0x00380058, true},
		{0x03fc03fc, true},
		{0x00000000, false},
		{0x00000001, false},
		{0x000003fe, false},
		{0x00020004, true},
		{0x00060004, false},
		{0x00010004, false},
	};
	for (unsigned i = 0; i < sizeof(list_headers) / sizeof(list_headers[0]); i++)
		okay &= check_list_header(argv[1], list_headers[i].header,
					  list_headers[i].accept);
	okay &= check_mainline(argv[2], -1, false, false) &&
		check_mainline(argv[2], -1, true, false) &&
		check_mainline(argv[2], -1, false, true);
	for (int index = 0; index < 8; index++)
		okay &= check_mainline(argv[2], index, false, false);
	okay &= check_mainline_mem_write(argv[2], 3, true) &&
		check_mainline_mem_write(argv[2], 5, true) &&
		check_mainline_mem_write(argv[2], 4, true) &&
		check_mainline_mem_write(argv[2], 3, false) &&
		check_mainline_reg_to_mem(argv[2], 0x400, true, true) &&
		check_mainline_reg_to_mem(argv[2], 0x982, true, true) &&
		check_mainline_reg_to_mem(argv[2], 0x400, false, true) &&
		check_mainline_reg_to_mem(argv[2], 0x401, true, true) &&
		check_mainline_reg_to_mem(argv[2], 0x400, true, false) &&
		check_mainline_scratch(argv[2], 0x885, 1, true) &&
		check_mainline_scratch(argv[2], 0x886, 1, true) &&
		check_mainline_scratch(argv[2], 0x885, 2, true) &&
		check_mainline_scratch(argv[2], 0x885, 1, false) &&
		check_mainline_sram_init(argv[2], 0x50e, 1, 1, true) &&
		check_mainline_sram_init(argv[2], 0x50e, 1, 0, true) &&
		check_mainline_sram_init(argv[2], 0x50f, 1, 1, true) &&
		check_mainline_sram_init(argv[2], 0x50e, 2, 1, true) &&
		check_mainline_sram_init(argv[2], 0x50e, 1, 1, false) &&
		check_mainline_wait_reg_mem(argv[2], -1, 1, true) &&
		check_mainline_wait_reg_mem(argv[2], -1, 3, true) &&
		check_mainline_wait_reg_mem(argv[2], -1, 0, true) &&
		check_mainline_wait_reg_mem(argv[2], -1, 1, false) &&
		check_mainline_wait_reg_mem_late(argv[2]) &&
		check_mainline_event_rejection(argv[2], 1, 0x18) &&
		check_mainline_event_rejection(argv[2], 1, 0x19) &&
		check_mainline_event_rejection(argv[2], 1, 0x31) &&
		check_mainline_event_rejection(argv[2], 4, 0x80000004) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 2, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6003, 1, 2, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 2, 2, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 0, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 0x1001, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 0xffffffff, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 0x1000, 0) &&
		check_ib_control_probe(argv[5], 3, 0x9ffc, 1, 1, 0) &&
		check_ib_control_probe(argv[5], 3, 0x9ffc, 1, 2, 0) &&
		check_ib_control_probe(argv[5], 3, 0x5ffc, 1, 1, 0) &&
		check_ib_control_probe(argv[5], 3, 0xfffffffc, 1, 2, 0) &&
		check_ib_control_probe(argv[5], 2, 0x6000, 1, 2, 0) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 2, 1) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 2, 2) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 2, 4) &&
		check_ib_control_probe(argv[5], 3, 0x6000, 1, 2, 5) &&
		check_ib_host_supplied_nested(argv[5]) &&
		check_ib_two_levels(argv[5]) &&
		check_mainline_unsupported_rejection(argv[2], 0x66, 1) &&
		check_mainline_unsupported_rejection(argv[2], 0x5f, 1) &&
		check_mainline_unsupported_rejection(argv[2], 0x53, 4) &&
		check_mainline_unsupported_rejection(argv[2], 0x3f, 3);
	for (int index = 0; index < 6; index++)
		okay &= check_mainline_wait_reg_mem(argv[2], index, 1, true);
	okay &= check_lock_probe(argv[3], 0x00380058, false, false, 4) &&
		check_lock_probe(argv[3], 0x00000000, false, false, 2) &&
		check_lock_probe(argv[3], 0x00380058, true, false, 3) &&
		check_lock_probe(argv[3], 0x00380058, false, true, 2) &&
		check_lock_release_after_contention(argv[3]) &&
		check_lock_packet_sequence(argv[3]) &&
		check_lock_preinit_whereami(argv[3]);
	okay &= check_reglist_apply(argv[4], false, false) &&
		check_reglist_apply(argv[4], true, false) &&
		check_reglist_apply(argv[4], false, true) &&
		check_reglist_max_length(argv[4]);
	return okay ? EXIT_SUCCESS : EXIT_FAILURE;
}
