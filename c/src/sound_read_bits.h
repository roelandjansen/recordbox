#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Bits, the highest first. Only for the files with "sound_read" in their name.
//

struct bits {
	const uint8_t *data;
	size_t at;
	size_t end;
	uint64_t cache;				// the next ones, at the top
	unsigned count;
	bool over;				// more was read than there is
};

static inline void refill(struct bits *b)
{
	while (b->count <= 56) {
		// (Behind the end come zeros.)
		if (b->at < b->end)
			b->cache |= (uint64_t)b->data[b->at] << (56 - b->count);
		b->at++;
		b->count += 8;
	}
}

static inline uint32_t take_bits(struct bits *b, unsigned n)
{
	uint32_t v;

	if (n == 0)
		return 0;
	if (b->count < n)
		refill(b);
	v = (uint32_t)(b->cache >> (64 - n));
	b->cache <<= n;
	b->count -= n;
	return v;
}

static inline int32_t take_signed(struct bits *b, unsigned n)
{
	const uint32_t v = take_bits(b, n);

	return n == 0 ? 0 : (int32_t)(v << (32 - n)) >> (32 - n);
}

// How many zeros there are before the next one
static inline uint32_t take_zeros(struct bits *b)
{
	uint32_t n = 0;

	for (;;) {
		unsigned here;

		if (b->count == 0) {
			if (b->at >= b->end) {
				b->over = true;
				return 0;
			}
			refill(b);
		}
		if (b->cache) {
			here = (unsigned)__builtin_clzll(b->cache);
			if (here < b->count) {
				b->cache = here == 63 ? 0 : b->cache << (here + 1);
				b->count -= here + 1;
				return n + here;
			}
		}
		n += b->count;
		b->cache = 0;
		b->count = 0;
	}
}

static inline size_t place_of_bits(const struct bits *b)
{
	return b->at - b->count / 8;
}
