// The loudness of tones whose loudness is known. The levels and the gates are those of EBU Tech 3341, tests 1 to 5.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include "../src/loudness.h"

#define PI 3.14159265358979323846

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

struct part {
	double seconds;
	double db;				// of a sine of 1 kHz in both channels
};

static float peak;

// In pieces of `size` samples.
static double measure(uint32_t rate, const struct part *parts, size_t count, size_t size)
{
	struct loudness *l = loudness_new(rate);
	float *x = malloc(2 * size * sizeof(*x));
	size_t have = 0;
	double at = 0;
	double level;

	for (size_t p = 0; p < count; p++) {
		const size_t frames = (size_t)(parts[p].seconds * rate + 0.5);

		for (size_t i = 0; i < frames; i++, at++) {
			x[2 * have] = x[2 * have + 1] = (float)(pow(10, parts[p].db / 20) * sin(2 * PI * 1000 * at / rate));
			if (++have == size) {
				CHECK(loudness_feed(l, x, have));
				have = 0;
			}
		}
	}
	CHECK(loudness_feed(l, x, have));
	level = loudness_level(l);
	peak = loudness_peak(l);
	free(x);
	loudness_free(l);
	return level;
}

#define MEASURE(rate, size, ...) measure(rate, (const struct part[]){ __VA_ARGS__ }, sizeof((const struct part[]){ __VA_ARGS__ }) / sizeof(struct part), size)

int main(void)
{
	static const uint32_t rates[] = { 44100, 48000, 96000, 32000, 44117 };

	for (size_t i = 0; i < sizeof(rates) / sizeof(*rates); i++) {
		const uint32_t r = rates[i];

		CHECK(fabs(MEASURE(r, 4096, { 20, -23 }) + 23) < 0.05);
		CHECK(fabsf(peak - 0.0708f) < 1e-4f);
		CHECK(fabs(MEASURE(r, 4096, { 20, -33 }) + 33) < 0.05);
		CHECK(fabs(MEASURE(r, 4096, { 10, -36 }, { 60, -23 }, { 10, -36 }) + 23) < 0.1);
		CHECK(fabs(MEASURE(r, 4096, { 10, -72 }, { 10, -36 }, { 60, -23 }, { 10, -36 }, { 10, -72 }) + 23) < 0.1);
		CHECK(fabs(MEASURE(r, 4096, { 20, -26 }, { 20.1, -20 }, { 20, -26 }) + 23) < 0.1);
	}
	// The size of the pieces makes no difference.
	CHECK(fabs(MEASURE(44100, 1, { 3, -20 }, { 1, -10 }) - MEASURE(44100, 100000, { 3, -20 }, { 1, -10 })) < 1e-9);
	CHECK(fabs(MEASURE(44100, 4411, { 3, -20 }, { 1, -10 }) - MEASURE(44100, 777, { 3, -20 }, { 1, -10 })) < 1e-9);
	// Silence, too short, and rates that no music has.
	CHECK(isinf(MEASURE(44100, 512, { 5, -200 })) && isinf(MEASURE(44100, 512, { 5, -71 })) && isinf(MEASURE(44100, 512, { 0.3999, 0 })));
	CHECK(isfinite(MEASURE(44100, 512, { 0.4, 0 })) && isinf(MEASURE(44100, 512, { 0, 0 })) && peak == 0);
	CHECK(isinf(MEASURE(0, 512, { 1, 0 })) && isinf(MEASURE(4, 512, { 100, 0 })));
	loudness_free(NULL);
	printf("loudness: %s\n", failures ? "FAILED" : "ok");
	return failures != 0;
}
