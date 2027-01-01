#include "unpack.h"

#include <string.h>

#define MAX_BITS 15
#define SYMBOLS 288
#define DISTANCES 32

struct bits {
	const uint8_t *data;
	size_t len;
	size_t at;		// in bits
	bool failed;
};

// How many codes there are of each length, and the symbols in the order of their codes.
struct codes {
	uint16_t count[MAX_BITS + 1];
	uint16_t symbol[SYMBOLS];
};

static unsigned take(struct bits *b, unsigned n)
{
	unsigned v = 0;

	if (b->failed || n > b->len * 8 - b->at) {
		b->failed = true;
		return 0;
	}
	for (unsigned i = 0; i < n; i++, b->at++)
		v |= ((unsigned)b->data[b->at / 8] >> b->at % 8 & 1u) << i;
	return v;
}

// False when there are more codes than fit in their lengths.
static bool make(struct codes *c, const uint8_t *lengths, size_t n)
{
	uint16_t next[MAX_BITS + 2] = { 0 };
	int left = 1;

	memset(c, 0, sizeof(*c));
	for (size_t i = 0; i < n; i++)
		c->count[lengths[i]]++;
	c->count[0] = 0;
	for (int i = 1; i <= MAX_BITS; i++) {
		left = left * 2 - c->count[i];
		if (left < 0)
			return false;
		next[i + 1] = (uint16_t)(next[i] + c->count[i]);
	}
	for (size_t i = 0; i < n; i++) {
		if (lengths[i])
			c->symbol[next[lengths[i]]++] = (uint16_t)i;
	}
	return true;
}

static unsigned symbol(struct bits *b, const struct codes *c)
{
	unsigned code = 0;
	unsigned first = 0;
	unsigned index = 0;

	for (int i = 1; i <= MAX_BITS && !b->failed; i++) {
		const unsigned count = c->count[i];

		code |= take(b, 1);
		if (code < first + count)
			return c->symbol[index + code - first];
		index += count;
		first = (first + count) << 1;
		code <<= 1;
	}
	b->failed = true;
	return 0;
}

static bool copy_plain(struct buf *out, struct bits *b, size_t max)
{
	b->at = (b->at + 7) / 8 * 8;

	const unsigned len = take(b, 16);
	const unsigned check = take(b, 16);

	if (b->failed || (len ^ check) != 0xffff || len > b->len - b->at / 8 || len > max - out->len)
		return false;
	buf_add(out, b->data + b->at / 8, len);
	b->at += (size_t)len * 8;
	return !out->failed;
}

static bool copy_packed(struct buf *out, struct bits *b, const struct codes *text, const struct codes *far, size_t max)
{
	static const uint16_t length_base[] = { 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258 };
	static const uint8_t length_bits[] = { 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0 };

	for (;;) {
		const unsigned s = symbol(b, text);

		if (b->failed || out->len >= max + (s == 256))
			return false;
		if (s == 256)
			return true;
		if (s < 256) {
			buf_add_u8(out, (uint8_t)s);
			if (out->failed)
				return false;
			continue;
		}
		if (s > 285)
			return false;

		const size_t len = length_base[s - 257] + take(b, length_bits[s - 257]);
		const unsigned d = symbol(b, far);
		// 1, 2, 3, 4, then two of each step, which doubles.
		const unsigned extra = d < 4 ? 0 : d / 2 - 1;

		if (b->failed || d > 29)
			return false;

		const size_t back = (d < 4 ? d : (2 + d % 2) << extra) + 1 + take(b, extra);

		if (b->failed || back > out->len || len > max - out->len || !buf_reserve(out, len))
			return false;
		// The parts can overlap: that repeats them.
		for (size_t i = 0; i < len; i++, out->len++)
			out->data[out->len] = out->data[out->len - back];
	}
}

static bool read_codes(struct bits *b, struct codes *text, struct codes *far)
{
	static const uint8_t order[] = { 16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15 };
	uint8_t lengths[SYMBOLS + DISTANCES] = { 0 };
	const unsigned texts = 257 + take(b, 5);
	const unsigned fars = 1 + take(b, 5);
	const unsigned n = 4 + take(b, 4);
	unsigned at = 0;

	if (b->failed || texts > 286 || fars > 30)
		return false;
	for (unsigned i = 0; i < n; i++)
		lengths[order[i]] = (uint8_t)take(b, 3);
	if (!make(text, lengths, 19))
		return false;
	memset(lengths, 0, sizeof(lengths));
	while (at < texts + fars) {
		const unsigned s = symbol(b, text);
		unsigned times = 1;
		uint8_t len = (uint8_t)s;

		if (s == 16) {
			if (!at)
				return false;
			len = lengths[at - 1];
			times = 3 + take(b, 2);
		} else if (s > 16) {
			len = 0;
			times = s == 17 ? 3 + take(b, 3) : 11 + take(b, 7);
		}
		if (b->failed || times > texts + fars - at)
			return false;
		while (times-- > 0)
			lengths[at++] = len;
	}
	return make(text, lengths, texts) && make(far, lengths + texts, fars);
}

static void fixed_codes(struct codes *text, struct codes *far)
{
	uint8_t lengths[SYMBOLS];

	for (size_t i = 0; i < SYMBOLS; i++)
		lengths[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
	make(text, lengths, SYMBOLS);
	memset(lengths, 5, DISTANCES);
	make(far, lengths, DISTANCES);
}

static bool unpack(struct buf *out, struct bits b, size_t max)
{
	bool last = false;

	if (out->len > max)
		return false;
	while (!last) {
		struct codes text;
		struct codes far;

		last = take(&b, 1);

		const unsigned kind = take(&b, 2);

		if (b.failed || kind == 3)
			return false;
		if (kind == 0) {
			if (!copy_plain(out, &b, max))
				return false;
			continue;
		}
		if (kind == 1)
			fixed_codes(&text, &far);
		else if (!read_codes(&b, &text, &far))
			return false;
		if (!copy_packed(out, &b, &text, &far, max))
			return false;
	}
	return true;
}

bool zlib_unpack(struct buf *out, const uint8_t *data, size_t len, size_t max)
{
	// Compression method 8, no dictionary.
	if (len < 2 || (data[0] & 0x0f) != 8 || (data[0] << 8 | data[1]) % 31 != 0 || data[1] & 0x20)
		return false;
	return unpack(out, (struct bits){ .data = data, .len = len, .at = 16 }, max);
}

bool deflate_unpack(struct buf *out, const uint8_t *data, size_t len, size_t max)
{
	return unpack(out, (struct bits){ .data = data, .len = len }, max);
}
