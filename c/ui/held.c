#include "held.h"

void held_begin(struct held *k, struct key_event *events, size_t count)
{
	for (size_t i = 0; i < count; i++) {
		struct key_event *e = &events[i];

		e->again = e->pressed && held_now(k, e->key);
		if (e->key >= HELD_MOST)
			continue;
		if (e->pressed)
			k->bits[e->key / 64] |= UINT64_C(1) << (e->key % 64);
		else
			k->bits[e->key / 64] &= ~(UINT64_C(1) << (e->key % 64));
	}
}

bool held_now(const struct held *k, uint32_t key)
{
	return key < HELD_MOST && (k->bits[key / 64] >> (key % 64) & 1);
}

bool held_match(uint32_t with, uint32_t wanted)
{
	return (wanted & ~with) == 0 && (with & HELD_CTRL) == (wanted & HELD_CTRL);
}
