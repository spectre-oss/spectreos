// SPDX-License-Identifier: GPL-2.0-only
#pragma once
#include <stdint.h>

// Legacy SDM845 HFI. The transport supplies private, stable ring snapshots.
// Only the transport may publish the indices to shared memory or signal IRQs.
enum { WORDS=1024, PERF_WORDS=43, BW_WORDS=160 };
struct ring {
    uint32_t read, write;
    uint32_t data[WORDS];
};
struct startup {
    uint32_t stage, boot, debug_addr, debug_size;
    uint32_t perf[PERF_WORDS-1];
};
enum result { WAIT, ACCEPT, REJECT, BAD_INDEX, NO_SPACE, BAD_LENGTH };
enum result a630_step(struct startup *,struct ring *,struct ring *);
