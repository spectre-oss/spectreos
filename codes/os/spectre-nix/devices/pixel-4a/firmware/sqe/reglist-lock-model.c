// SPDX-License-Identifier: MIT
/* Host-only model of the public KGSL CPU/SQE register-list lock. */
#include <assert.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

#define LIST_WORDS 1020u
#define ROUNDS 10000u

struct list_page {
	atomic_uint flag_ucode;
	atomic_uint flag_kmd;
	atomic_uint turn;
	uint16_t length;
	uint16_t offset;
	uint32_t words[LIST_WORDS];
};

static struct list_page page;
_Static_assert(sizeof(struct list_page) == 4096, "KGSL list page layout changed");
static atomic_uint critical_count;
static atomic_bool finished;
static atomic_uint snapshots;

/* KMD uses turn=0; the complementary SQE side uses turn=1. */
static bool acquire(unsigned who, unsigned max_spins)
{
	atomic_uint *own = who ? &page.flag_ucode : &page.flag_kmd;
	atomic_uint *other = who ? &page.flag_kmd : &page.flag_ucode;
	atomic_store_explicit(own, 1, memory_order_seq_cst);
	atomic_store_explicit(&page.turn, who, memory_order_seq_cst);
	for (unsigned spin = 0; spin < max_spins; spin++) {
		if (!atomic_load_explicit(other, memory_order_seq_cst) ||
		    atomic_load_explicit(&page.turn, memory_order_seq_cst) != who)
			return true;
		sched_yield();
	}
	atomic_store_explicit(own, 0, memory_order_seq_cst);
	return false;
}

static void release(unsigned who)
{
	atomic_store_explicit(who ? &page.flag_ucode : &page.flag_kmd,
			      0, memory_order_seq_cst);
}

static bool valid_header(uint16_t length, uint16_t offset)
{
	return length && !(length & 1) && length <= LIST_WORDS &&
	       !(offset & 1) && offset <= length;
}

static void *writer(void *unused)
{
	(void)unused;
	for (uint32_t epoch = 1; epoch <= ROUNDS; epoch++) {
		assert(acquire(0, 1000000));
		assert(atomic_fetch_add(&critical_count, 1) == 0);
		page.length = 4;
		page.offset = 2;
		page.words[0] = epoch;
		page.words[1] = epoch ^ 0x55aa55aa;
		page.words[2] = epoch + 1;
		page.words[3] = epoch ^ 0xaa55aa55;
		assert(atomic_fetch_sub(&critical_count, 1) == 1);
		release(0);
	}
	atomic_store(&finished, true);
	return NULL;
}

static void *reader(void *unused)
{
	(void)unused;
	do {
		assert(acquire(1, 1000000));
		assert(atomic_fetch_add(&critical_count, 1) == 0);
		uint16_t length = page.length;
		uint16_t offset = page.offset;
		if (length) {
			assert(valid_header(length, offset));
			uint32_t epoch = page.words[0];
			assert(length == 4 && offset == 2 &&
			       page.words[1] == (epoch ^ 0x55aa55aa) &&
			       page.words[2] == epoch + 1 &&
			       page.words[3] == (epoch ^ 0xaa55aa55));
			atomic_fetch_add(&snapshots, 1);
		}
		assert(atomic_fetch_sub(&critical_count, 1) == 1);
		release(1);
	} while (!atomic_load(&finished));
	return NULL;
}

int main(void)
{
	assert(valid_header(2, 0));
	assert(valid_header(1020, 1020));
	assert(!valid_header(0, 0));
	assert(!valid_header(1, 0));
	assert(!valid_header(1022, 0));
	assert(!valid_header(4, 1));
	assert(!valid_header(4, 6));

	/* An unresponsive peer causes a bounded failure and clears our flag. */
	atomic_store(&page.flag_kmd, 1);
	assert(!acquire(1, 64));
	assert(atomic_load(&page.flag_ucode) == 0);
	atomic_store(&page.flag_kmd, 0);

	pthread_t kmd, sqe;
	assert(!pthread_create(&kmd, NULL, writer, NULL));
	assert(!pthread_create(&sqe, NULL, reader, NULL));
	assert(!pthread_join(kmd, NULL));
	assert(!pthread_join(sqe, NULL));
	assert(atomic_load(&snapshots) > 0);
	assert(atomic_load(&page.flag_kmd) == 0);
	assert(atomic_load(&page.flag_ucode) == 0);
	printf("KGSL lock model: %u writer rounds, %u consistent snapshots; timeout clears flag\n",
	       ROUNDS, atomic_load(&snapshots));
	return 0;
}
