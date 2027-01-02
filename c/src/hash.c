// For O_CLOEXEC.
#define _POSIX_C_SOURCE 200809L

#include "hash.h"

#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static const uint32_t keys[64] = {
	0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
	0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
	0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
	0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
};

static uint32_t turn(uint32_t v, int n)
{
	return v >> n | v << (32 - n);
}

// One step. Instead of moving the eight numbers on, the next step finds them one place further; `k` is the place of its word.
#define STEP(a, b, c, d, e, f, g, h, k) do { \
	const uint32_t one = (h) + (turn(e, 6) ^ turn(e, 11) ^ turn(e, 25)) + ((g) ^ ((e) & ((f) ^ (g)))) + keys[i + (k)] + w[k]; \
	\
	(d) += one; \
	(h) = one + (turn(a, 2) ^ turn(a, 13) ^ turn(a, 22)) + (((a) & (b)) | ((c) & ((a) | (b)))); \
} while (0)

#define EIGHT(k) do { \
	STEP(a, b, c, d, e, f, g, h, k); \
	STEP(h, a, b, c, d, e, f, g, (k) + 1); \
	STEP(g, h, a, b, c, d, e, f, (k) + 2); \
	STEP(f, g, h, a, b, c, d, e, (k) + 3); \
	STEP(e, f, g, h, a, b, c, d, (k) + 4); \
	STEP(d, e, f, g, h, a, b, c, (k) + 5); \
	STEP(c, d, e, f, g, h, a, b, (k) + 6); \
	STEP(b, c, d, e, f, g, h, a, (k) + 7); \
} while (0)

// The word at `k` for the next sixteen steps
#define NEXT(k) do { \
	const uint32_t x = w[((k) + 1) % 16]; \
	const uint32_t y = w[((k) + 14) % 16]; \
	\
	w[k] += (turn(x, 7) ^ turn(x, 18) ^ x >> 3) + w[((k) + 9) % 16] + (turn(y, 17) ^ turn(y, 19) ^ y >> 10); \
} while (0)

static void blocks(uint32_t state[8], const uint8_t *in, size_t count)
{
	for (; count; count--, in += 64) {
		uint32_t w[16];
		uint32_t a = state[0], b = state[1], c = state[2], d = state[3], e = state[4], f = state[5], g = state[6], h = state[7];

		for (size_t i = 0; i < 16; i++)
			w[i] = (uint32_t)in[i * 4] << 24 | (uint32_t)in[i * 4 + 1] << 16 | (uint32_t)in[i * 4 + 2] << 8 | in[i * 4 + 3];
		for (size_t i = 0; i < 64; i += 16) {
			if (i) {
				NEXT(0); NEXT(1); NEXT(2); NEXT(3); NEXT(4); NEXT(5); NEXT(6); NEXT(7);
				NEXT(8); NEXT(9); NEXT(10); NEXT(11); NEXT(12); NEXT(13); NEXT(14); NEXT(15);
			}
			EIGHT(0);
			EIGHT(8);
		}
		state[0] += a;
		state[1] += b;
		state[2] += c;
		state[3] += d;
		state[4] += e;
		state[5] += f;
		state[6] += g;
		state[7] += h;
	}
}

void hash_start(struct hash *h)
{
	*h = (struct hash){ .state = { 0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19 } };
}

void hash_add(struct hash *h, const void *data, size_t len)
{
	const uint8_t *in = data;
	const size_t had = h->len % 64;

	h->len += len;
	if (had) {
		const size_t n = len < 64 - had ? len : 64 - had;

		memcpy(h->rest + had, in, n);
		if (had + n < 64)
			return;
		blocks(h->state, h->rest, 1);
		in += n;
		len -= n;
	}
	blocks(h->state, in, len / 64);
	if (len % 64)
		memcpy(h->rest, in + len / 64 * 64, len % 64);
}

void hash_end(struct hash *h, uint8_t code[HASH_LEN])
{
	const uint64_t bits = h->len * 8;
	uint8_t end[72] = { 0x80 };
	const size_t fill = (h->len % 64 < 56 ? 56 : 120) - h->len % 64;

	for (size_t i = 0; i < 8; i++)
		end[fill + i] = (uint8_t)(bits >> (56 - 8 * i));
	hash_add(h, end, fill + 8);
	for (size_t i = 0; i < HASH_LEN; i++)
		code[i] = (uint8_t)(h->state[i / 4] >> (24 - 8 * (i % 4)));
}

bool hash_file(const char *path, uint8_t code[HASH_LEN])
{
	const size_t size = 1 << 18;
	uint8_t *const in = malloc(size);
	const int fd = in ? open(path, O_RDONLY | O_CLOEXEC) : -1;
	struct hash h;
	ssize_t n = -1;
	int error = errno;

	hash_start(&h);
	while (fd >= 0) {
		n = read(fd, in, size);
		if (n > 0)
			hash_add(&h, in, (size_t)n);
		else if (n == 0 || errno != EINTR)
			break;
	}
	if (fd >= 0) {
		error = errno;
		close(fd);
	}
	if (n == 0)
		hash_end(&h, code);
	free(in);
	errno = error;
	return n == 0;
}
