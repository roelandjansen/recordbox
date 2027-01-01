#include "sound_file.h"

#include <string.h>

static void add_little(struct buf *out, uint32_t v, size_t bytes)
{
	for (size_t i = 0; i < bytes; i++)
		buf_add_u8(out, (uint8_t)(v >> (8 * i)));
}

static void add_big(struct buf *out, uint32_t v, size_t bytes)
{
	for (size_t i = bytes; i-- > 0;)
		buf_add_u8(out, (uint8_t)(v >> (8 * i)));
}

//
// WAV and AIFF: the samples as they are
//

void sound_wav(struct buf *out, const struct sound *s)
{
	const size_t bytes = s->bits / 8;
	const uint32_t data = (uint32_t)(s->count * bytes);

	buf_reserve(out, 44 + s->count * bytes + 1);
	buf_add(out, "RIFF", 4);
	add_little(out, 36 + data + (data & 1), 4);
	buf_add(out, "WAVEfmt ", 8);
	add_little(out, 16, 4);
	add_little(out, 1, 2);
	add_little(out, s->channels, 2);
	add_little(out, s->rate, 4);
	add_little(out, s->rate * s->channels * (uint32_t)bytes, 4);
	add_little(out, s->channels * (uint32_t)bytes, 2);
	add_little(out, s->bits, 2);
	buf_add(out, "data", 4);
	add_little(out, data, 4);
	for (size_t i = 0; i < s->count; i++)
		add_little(out, (uint32_t)s->samples[i], bytes);
	buf_add_zeros(out, data & 1);
}

// The rate as the number of 80 bits that AIFF has for it
static void add_rate(struct buf *out, uint32_t rate)
{
	uint32_t exponent = 16383 + 31;

	if (!rate) {
		buf_add_zeros(out, 10);
		return;
	}
	while (!(rate & 0x80000000u)) {
		rate <<= 1;
		exponent--;
	}
	add_big(out, exponent, 2);
	add_big(out, rate, 4);
	buf_add_zeros(out, 4);
}

void sound_aiff(struct buf *out, const struct sound *s)
{
	const size_t bytes = s->bits / 8;
	const uint32_t data = (uint32_t)(s->count * bytes);

	buf_reserve(out, 54 + s->count * bytes + 1);
	buf_add(out, "FORM", 4);
	add_big(out, 4 + 26 + 16 + data + (data & 1), 4);
	buf_add(out, "AIFFCOMM", 8);
	add_big(out, 18, 4);
	add_big(out, s->channels, 2);
	add_big(out, (uint32_t)(s->count / (s->channels ? s->channels : 1)), 4);
	add_big(out, s->bits, 2);
	add_rate(out, s->rate);
	buf_add(out, "SSND", 4);
	add_big(out, 8 + data, 4);
	buf_add_zeros(out, 8);
	for (size_t i = 0; i < s->count; i++)
		add_big(out, (uint32_t)s->samples[i], bytes);
	buf_add_zeros(out, data & 1);
}

//
// FLAC: each sample is foretold from those before it, and only the difference is written, in a code that is short for
// small numbers (of Rice). https://www.rfc-editor.org/rfc/rfc9639
//

#define LONGEST_BLOCK 4096
#define MOST_PARTS 256				// of a block, each with its own code
#define MOST_ORDER 4				// how many samples before it are used

struct bits {
	struct buf *out;
	uint64_t held;				// `count` bits that are not in `out` yet
	uint32_t count;
};

static void put(struct bits *b, uint64_t v, uint32_t count)
{
	while (count) {
		const uint32_t n = count < 32 ? count : 32;

		count -= n;
		b->held = (b->held << n) | ((v >> count) & ((UINT64_C(1) << n) - 1));
		b->count += n;
		while (b->count >= 8) {
			b->count -= 8;
			buf_add_u8(b->out, (uint8_t)(b->held >> b->count));
		}
		b->held &= (UINT64_C(1) << b->count) - 1;
	}
}

static void put_sample(struct bits *b, int32_t v, uint32_t count)
{
	put(b, (uint64_t)(int64_t)v, count);
}

// A number in Rice's code: what is above the lowest `k` bits as so many zeros and a 1, and then those bits.
static void put_rice(struct bits *b, uint32_t v, uint32_t k)
{
	uint32_t zeros = v >> k;

	for (; zeros >= 32; zeros -= 32)
		put(b, 0, 32);
	put(b, 1, zeros + 1);
	put(b, v, k);
}

// As UTF-8 would have it, for numbers up to 31 bits
static void put_number(struct bits *b, uint32_t v)
{
	uint32_t more = 1;

	if (v < 0x80) {
		put(b, v, 8);
		return;
	}
	while (more < 5 && v >> (5 * more + 6))
		more++;
	put(b, ((0xff00u >> (more + 1)) & 0xff) | (v >> (6 * more)), 8);
	while (more--)
		put(b, 0x80 | ((v >> (6 * more)) & 0x3f), 8);
}

static uint32_t checksum(const uint8_t *data, size_t len, uint32_t bits, uint32_t polynomial)
{
	const uint32_t top = 1u << (bits - 1);
	uint32_t c = 0;

	for (size_t i = 0; i < len; i++) {
		c ^= (uint32_t)data[i] << (bits - 8);
		for (int k = 0; k < 8; k++)
			c = c & top ? (c << 1) ^ polynomial : c << 1;
	}
	return c & ((top << 1) - 1);
}

// How one channel of a block is written
struct plan {
	int32_t samples[LONGEST_BLOCK];
	uint32_t codes[LONGEST_BLOCK];	// the differences, without a sign: 0, -1, 1, -2, ...
	uint32_t bits;					// of a sample
	bool plain;						// the samples as they are
	size_t order;
	uint32_t splits;				// it has 1 << splits parts
	uint32_t parts[MOST_PARTS];		// their codes
	uint64_t cost;					// in bits
};

// (Of sound with more than 16 bits, the differences can be larger than 4 bits for the code allow.)
static uint32_t code_bits(uint32_t bits)
{
	return bits > 17 ? 5 : 4;
}

static void find_codes(const int32_t *x, size_t n, size_t order, uint32_t *codes)
{
	for (size_t i = order; i < n; i++) {
		int32_t d = x[i];

		if (order == 1)
			d = x[i] - x[i - 1];
		else if (order == 2)
			d = x[i] - 2 * x[i - 1] + x[i - 2];
		else if (order == 3)
			d = x[i] - 3 * x[i - 1] + 3 * x[i - 2] - x[i - 3];
		else if (order == 4)
			d = x[i] - 4 * x[i - 1] + 6 * x[i - 2] - 4 * x[i - 3] + x[i - 4];
		codes[i - order] = d < 0 ? ~((uint32_t)d << 1) : (uint32_t)d << 1;
	}
}

// The code that takes the least room for these numbers
static uint32_t best_code(const uint32_t *codes, size_t n, uint32_t most, uint64_t *cost)
{
	uint64_t sum = 0;
	uint32_t near = 0;
	uint32_t best = 0;

	for (size_t i = 0; i < n; i++)
		sum += codes[i];
	// It is close to the size of the mean.
	while (near < most && n && sum / n >> (near + 1))
		near++;
	*cost = UINT64_MAX;
	for (uint32_t k = near ? near - 1 : 0; k <= near + 1 && k <= most; k++) {
		uint64_t bits = (uint64_t)n * (k + 1);

		for (size_t i = 0; i < n; i++)
			bits += codes[i] >> k;
		if (bits < *cost) {
			*cost = bits;
			best = k;
		}
	}
	return best;
}

static void make_plan(struct plan *p, size_t n, uint32_t bits, size_t most_order, uint32_t most_splits)
{
	uint32_t codes[LONGEST_BLOCK];
	const uint32_t size = code_bits(bits);

	p->bits = bits;
	p->plain = true;
	p->cost = (uint64_t)n * bits;
	for (size_t order = 0; order <= most_order && order < n; order++) {
		find_codes(p->samples, n, order, codes);
		for (uint32_t splits = 0; splits <= most_splits; splits++) {
			const size_t part = n >> splits;
			uint32_t parts[MOST_PARTS];
			uint64_t cost = (uint64_t)order * bits + 6;
			size_t at = 0;

			if (part << splits != n || part <= order)
				break;
			for (size_t i = 0; i < (size_t)1 << splits; i++) {
				const size_t count = part - (i ? 0 : order);
				uint64_t own;

				parts[i] = best_code(codes + at, count, (1u << size) - 2, &own);
				cost += size + own;
				at += count;
			}
			if (cost < p->cost) {
				p->plain = false;
				p->order = order;
				p->splits = splits;
				p->cost = cost;
				memcpy(p->parts, parts, sizeof(*parts) << splits);
				memcpy(p->codes, codes, sizeof(*codes) * (n - order));
			}
		}
	}
}

static void put_channel(struct bits *b, const struct plan *p, size_t n)
{
	const uint32_t size = code_bits(p->bits);
	size_t at = 0;

	put(b, p->plain ? 1 << 1 : (8 | p->order) << 1, 8);
	for (size_t i = 0; i < (p->plain ? n : p->order); i++)
		put_sample(b, p->samples[i], p->bits);
	if (p->plain)
		return;
	put(b, size - 4, 2);
	put(b, p->splits, 4);
	for (size_t i = 0; i < (size_t)1 << p->splits; i++) {
		const size_t end = ((i + 1) * (n >> p->splits)) - p->order;

		put(b, p->parts[i], size);
		for (; at < end; at++)
			put_rice(b, p->codes[at], p->parts[i]);
	}
}

// What is tried at each level
struct effort {
	size_t block;
	size_t order;
	uint32_t splits;
};

static void put_block(struct buf *out, const struct sound *s, size_t from, size_t n, uint32_t number, const struct effort *e, struct plan plans[4])
{
	enum { LEFT, RIGHT, MIDDLE, SIDE };
	const size_t start = out->len;
	const uint32_t splits = n == e->block ? e->splits : 0;
	const int32_t *const x = s->samples + from * s->channels;
	struct bits b = { .out = out };
	bool middle = false;

	for (size_t i = 0; i < n; i++) {
		if (s->channels == 1) {
			plans[LEFT].samples[i] = x[i];
			continue;
		}
		plans[LEFT].samples[i] = x[i * 2];
		plans[RIGHT].samples[i] = x[i * 2 + 1];
		plans[MIDDLE].samples[i] = (x[i * 2] + x[i * 2 + 1]) >> 1;
		plans[SIDE].samples[i] = x[i * 2] - x[i * 2 + 1];
	}
	for (size_t i = 0; i < s->channels; i++)
		make_plan(&plans[i], n, s->bits, e->order, splits);
	// Two channels are often much the same: then the mean and the difference are smaller.
	if (s->channels == 2 && e->block == LONGEST_BLOCK) {
		make_plan(&plans[MIDDLE], n, s->bits, e->order, splits);
		make_plan(&plans[SIDE], n, s->bits + 1u, e->order, splits);
		middle = plans[MIDDLE].cost + plans[SIDE].cost < plans[LEFT].cost + plans[RIGHT].cost;
	}
	put(&b, 0xfff8, 16);
	put(&b, n == 4096 ? 12 : n == 1152 ? 3 : 7, 4);
	put(&b, s->rate == 44100 ? 9 : s->rate == 48000 ? 10 : 0, 4);
	put(&b, middle ? 10 : s->channels - 1, 4);
	put(&b, s->bits == 24 ? 6 : 4, 3);
	put(&b, 0, 1);
	put_number(&b, number);
	if (n != 4096 && n != 1152)
		put(&b, n - 1, 16);
	if (out->failed)
		return;
	put(&b, checksum(out->data + start, out->len - start, 8, 0x07), 8);
	for (size_t i = 0; i < s->channels; i++)
		put_channel(&b, &plans[i + (middle ? MIDDLE : LEFT)], n);
	if (b.count)
		put(&b, 0, 8 - b.count);
	if (!out->failed)
		put(&b, checksum(out->data + start, out->len - start, 16, 0x8005), 16);
}

void sound_flac(struct buf *out, const struct sound *s, int level)
{
	static const struct effort efforts[] = { { 1152, 1, 0 }, { 1152, 2, 0 }, { 1152, 2, 2 }, { 4096, 3, 2 }, { 4096, MOST_ORDER, 3 }, { 4096, 4, 4 }, { 4096, 4, 5 }, { 4096, 4, 6 }, { 4096, 4, 8 } };
	const struct effort *const e = &efforts[level < 0 ? 0 : level > 8 ? 8 : level];
	const size_t frames = s->count / s->channels;
	struct bits b = { .out = out };
	struct buf plans = { 0 };
	uint32_t number = 0;

	buf_add_zeros(&plans, 4 * sizeof(struct plan));
	if (plans.failed) {
		out->failed = true;
		return;
	}
	buf_add(out, "fLaC", 4);
	// The only block about the file, 34 bytes long. The sizes of the blocks with sound, and a checksum of it, are not told.
	put(&b, 0x80, 8);
	put(&b, 34, 24);
	put(&b, e->block, 16);
	put(&b, e->block, 16);
	put(&b, 0, 48);
	put(&b, s->rate, 20);
	put(&b, s->channels - 1u, 3);
	put(&b, s->bits - 1u, 5);
	put(&b, frames, 36);
	buf_add_zeros(out, 16);
	for (size_t at = 0; at < frames && !out->failed; at += e->block)
		put_block(out, s, at, frames - at < e->block ? frames - at : e->block, number++, e, (struct plan *)(void *)plans.data);
	buf_free(&plans);
}
