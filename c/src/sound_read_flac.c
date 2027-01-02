#include "sound_read_flac.h"

#include <string.h>

// More than this is not believed to be lost when the length of the file is not known.
#define GAP_MAX (1u << 24)
#define ORDER_MAX 32

//
// Bits, the highest first
//

struct bits {
	const uint8_t *data;
	size_t at;
	size_t end;
	uint64_t cache;				// the next ones, at the top
	unsigned count;
	bool over;				// more was read than there is
};

static void refill(struct bits *b)
{
	while (b->count <= 56) {
		// (Behind the end come zeros.)
		if (b->at < b->end)
			b->cache |= (uint64_t)b->data[b->at] << (56 - b->count);
		b->at++;
		b->count += 8;
	}
}

static uint32_t take_bits(struct bits *b, unsigned n)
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

static int32_t take_signed(struct bits *b, unsigned n)
{
	const uint32_t v = take_bits(b, n);

	return n == 0 ? 0 : (int32_t)(v << (32 - n)) >> (32 - n);
}

// How many zeros there are before the next one
static uint32_t take_zeros(struct bits *b)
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

static size_t place_of_bits(const struct bits *b)
{
	return b->at - b->count / 8;
}

//
// The head of a block
//

struct head {
	size_t len;
	uint64_t first;				// its first frame
	uint32_t block;
	unsigned sides;				// 0 to 7: one more channel than that; 8 to 10: two, one of them the difference
	unsigned bits;
};

static uint8_t sum8(const uint8_t *s, size_t len)
{
	uint8_t sum = 0;

	for (size_t i = 0; i < len; i++) {
		sum ^= s[i];
		for (int k = 0; k < 8; k++)
			sum = (uint8_t)(sum & 0x80 ? sum << 1 ^ 0x07 : sum << 1);
	}
	return sum;
}

static uint16_t sum16(const uint8_t *s, size_t len)
{
	static const uint16_t table[16] = {
		0x0000, 0x8005, 0x800f, 0x000a, 0x801b, 0x001e, 0x0014, 0x8011, 0x8033, 0x0036, 0x003c, 0x8039, 0x0028, 0x802d, 0x8027, 0x0022,
	};
	uint16_t sum = 0;

	for (size_t i = 0; i < len; i++) {
		sum = (uint16_t)(sum << 4 ^ table[sum >> 12 ^ s[i] >> 4]);
		sum = (uint16_t)(sum << 4 ^ table[sum >> 12 ^ (s[i] & 15)]);
	}
	return sum;
}

// A number in 1 to 7 bytes, as in UTF-8
static size_t read_number(const uint8_t *s, uint64_t *number)
{
	size_t len = 1;

	*number = s[0];
	if (s[0] < 0x80)
		return 1;
	while (len < 8 && s[0] & 0x80 >> len)
		len++;
	if (len == 1 || len == 8)
		return 0;
	*number = s[0] & 0x7fu >> len;
	for (size_t i = 1; i < len; i++) {
		if ((s[i] & 0xc0) != 0x80)
			return 0;
		*number = *number << 6 | (s[i] & 0x3f);
	}
	return len;
}

static bool read_head(const struct flac *f, size_t at, struct head *h)
{
	static const uint8_t bits[8] = { 0, 8, 12, 0, 16, 20, 24, 0 };
	// (The longest head has 16 bytes; those behind the end are 0.)
	uint8_t s[20] = { 0 };
	unsigned block;
	unsigned rate;
	uint64_t number;
	size_t n;

	memcpy(s, f->data + at, f->len - at < 16 ? f->len - at : 16);
	if (s[0] != 0xff || (s[1] & 0xfe) != 0xf8)
		return false;
	block = s[2] >> 4;
	rate = s[2] & 15;
	h->sides = s[3] >> 4;
	h->bits = s[3] >> 1 & 7;
	if (block == 0 || rate == 15 || h->sides > 10 || h->bits == 3 || h->bits == 7 || s[3] & 1)
		return false;
	h->bits = h->bits ? bits[h->bits] : f->bits;
	n = read_number(s + 4, &number);
	if (n == 0)
		return false;
	h->len = 4 + n;
	if (block == 6) {
		h->block = s[h->len] + 1u;
		h->len++;
	} else if (block == 7) {
		h->block = (unsigned)(s[h->len] << 8 | s[h->len + 1]) + 1;
		h->len += 2;
	} else {
		h->block = block == 1 ? 192 : block < 6 ? 576u << (block - 2) : 256u << (block - 8);
	}
	h->len += rate == 12 ? 1 : rate == 13 || rate == 14 ? 2 : 0;
	h->first = s[1] & 1 ? number : number * f->block;
	return sum8(s, h->len) == s[h->len] && (h->sides < 8 ? h->sides + 1 : 2) == f->channels && f->len - at > h->len++;
}

//
// One channel of a block
//

static bool read_rest(struct bits *b, int32_t *out, uint32_t block, unsigned order)
{
	const unsigned method = take_bits(b, 2);
	const unsigned parts = take_bits(b, 4);
	const unsigned wide = method ? 5 : 4;
	uint32_t at = order;

	if (method > 1 || (block & ((1u << parts) - 1)) || block >> parts < order)
		return false;
	for (uint32_t p = 0; p < 1u << parts; p++) {
		const uint32_t end = (p + 1) * (block >> parts);
		const unsigned rice = take_bits(b, wide);

		if (rice == (1u << wide) - 1) {
			const unsigned n = take_bits(b, 5);

			while (at < end)
				out[at++] = take_signed(b, n);
		} else {
			while (at < end) {
				const uint32_t high = take_zeros(b);
				const uint32_t v = (rice ? high << rice : high) | take_bits(b, rice);

				if (b->over)
					return false;
				out[at++] = (int32_t)(v >> 1 ^ (0 - (v & 1)));
			}
		}
		if (b->at > b->end + 8)
			return false;
	}
	return true;
}

// (Sums go round when a file is damaged, hence without signs.)
static void add_fixed(int32_t *x, uint32_t block, unsigned order)
{
	uint32_t *const s = (uint32_t *)x;

	if (order == 1) {
		for (uint32_t i = 1; i < block; i++)
			s[i] += s[i - 1];
	} else if (order == 2) {
		for (uint32_t i = 2; i < block; i++)
			s[i] += 2 * s[i - 1] - s[i - 2];
	} else if (order == 3) {
		for (uint32_t i = 3; i < block; i++)
			s[i] += 3 * (s[i - 1] - s[i - 2]) + s[i - 3];
	} else if (order == 4) {
		for (uint32_t i = 4; i < block; i++)
			s[i] += 4 * (s[i - 1] + s[i - 3]) - 6 * s[i - 2] - s[i - 4];
	}
}

static void add_predicted(int32_t *x, uint32_t block, const int32_t *factors, unsigned order, unsigned shift, bool wide)
{
	// The one for the oldest sample first
	int32_t turned[ORDER_MAX];

	for (unsigned k = 0; k < order; k++)
		turned[k] = factors[order - 1 - k];
	for (uint32_t i = order; i < block; i++) {
		const int32_t *const before = x + i - order;

		if (wide) {
			int64_t sum = 0;

			for (unsigned k = 0; k < order; k++)
				sum += (int64_t)turned[k] * before[k];
			x[i] = (int32_t)((uint32_t)x[i] + (uint32_t)(sum >> shift));
		} else {
			uint32_t sum = 0;

			for (unsigned k = 0; k < order; k++)
				sum += (uint32_t)turned[k] * (uint32_t)before[k];
			x[i] = (int32_t)((uint32_t)x[i] + (uint32_t)((int32_t)sum >> shift));
		}
	}
}

static bool read_channel(struct bits *b, int32_t *out, uint32_t block, unsigned bits)
{
	const unsigned zero = take_bits(b, 1);
	const unsigned type = take_bits(b, 6);
	unsigned wasted = take_bits(b, 1);

	if (wasted)
		wasted = take_zeros(b) + 1;
	if (zero || wasted >= bits)
		return false;
	bits -= wasted;
	if (type == 0) {
		const int32_t v = take_signed(b, bits);

		for (uint32_t i = 0; i < block; i++)
			out[i] = v;
	} else if (type == 1) {
		for (uint32_t i = 0; i < block; i++)
			out[i] = take_signed(b, bits);
	} else if ((type >= 8 && type <= 12) || type >= 32) {
		const unsigned order = type >= 32 ? type - 31 : type - 8;
		int32_t factors[ORDER_MAX];
		unsigned precision = 0;
		int32_t shift = 0;

		if (order > block)
			return false;
		for (unsigned i = 0; i < order; i++)
			out[i] = take_signed(b, bits);
		if (type >= 32) {
			precision = take_bits(b, 4) + 1;
			shift = take_signed(b, 5);
			if (precision == 16 || shift < 0)
				return false;
			for (unsigned i = 0; i < order; i++)
				factors[i] = take_signed(b, precision);
		}
		if (!read_rest(b, out, block, order))
			return false;
		if (type < 32) {
			add_fixed(out, block, order);
		} else {
			unsigned room = bits + precision;

			for (unsigned n = order; n > 1; n = (n + 1) / 2)
				room++;
			add_predicted(out, block, factors, order, (unsigned)shift, room > 32);
		}
	} else {
		return false;
	}
	if (wasted) {
		for (uint32_t i = 0; i < block; i++)
			out[i] = (int32_t)((uint32_t)out[i] << wasted);
	}
	return true;
}

static void join_sides(int32_t *a, int32_t *b, uint32_t block, unsigned sides)
{
	uint32_t *const l = (uint32_t *)a;
	uint32_t *const r = (uint32_t *)b;

	for (uint32_t i = 0; i < block; i++) {
		if (sides == 8) {
			r[i] = l[i] - r[i];
		} else if (sides == 9) {
			l[i] += r[i];
		} else {
			const uint32_t middle = l[i] << 1 | (r[i] & 1);

			l[i] = (uint32_t)((int32_t)(middle + r[i]) >> 1);
			r[i] = (uint32_t)((int32_t)(middle - r[i]) >> 1);
		}
	}
}

// The block at `at`; its length in the file, or 0 when it is damaged
static size_t read_block(struct flac *f, size_t at, const struct head *h)
{
	struct bits b = { .data = f->data, .at = at + h->len, .end = f->len };
	size_t end;

	for (unsigned c = 0; c < f->channels; c++) {
		const bool side = (h->sides == 8 && c == 1) || (h->sides == 9 && c == 0) || (h->sides == 10 && c == 1);

		if (!read_channel(&b, f->samples + (size_t)c * FLAC_BLOCK_MAX, h->block, h->bits + side))
			goto damaged;
	}
	end = place_of_bits(&b);
	if (end > b.end || b.end - end < 2 || sum16(f->data + at, end - at) != (f->data[end] << 8 | f->data[end + 1]))
		goto damaged;
	if (h->sides >= 8)
		join_sides(f->samples, f->samples + FLAC_BLOCK_MAX, h->block, h->sides);
	return end + 2 - at;

damaged:
	// (Not when the file ends in it)
	f->damage = place_of_bits(&b) <= b.end;
	return 0;
}

size_t flac_next(struct flac *f, uint64_t *gap, unsigned *bits)
{
	f->damage = false;

	*gap = 0;
	while (f->len - f->at > 6 && (f->total == 0 || f->done < f->total)) {
		struct head h;
		const uint8_t *next;
		size_t len = 0;

		if (read_head(f, f->at, &h)) {
			// (Not one that was there already, and not too far away)
			if (h.first >= f->done && (f->total ? h.first < f->total : h.first - f->done <= GAP_MAX))
				len = read_block(f, f->at, &h);
		}
		if (len) {
			*gap = h.first - f->done;
			if (*gap)
				f->damaged += (size_t)((*gap + h.block - 1) / h.block);
			f->at += len;
			if (f->total && h.block > f->total - h.first)
				h.block = (uint32_t)(f->total - h.first);
			f->done = h.first + h.block;
			*bits = h.bits;
			return h.block;
		}
		next = memchr(f->data + f->at + 1, 0xff, f->len - f->at - 1);
		if (!next) {
			f->at = f->len;
			break;
		}
		f->at = (size_t)(next - f->data);
	}
	// The last one of a file is damaged.
	if (f->damage && f->done < f->total)
		f->damaged++;
	return 0;
}
