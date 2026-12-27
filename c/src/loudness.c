#include "loudness.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#define PI 3.14159265358979323846

// The power is taken over 0.4 s, every 0.1 s.
#define STEPS 4

struct loudness {
	//
	// The filter: how the ear weighs low and high sounds
	//
	double b[5];
	double a[5];
	double past[4][2];		// of both channels
	//
	// The power, as the sum of the squares
	//
	size_t step;			// samples in 0.1 s
	size_t done;			// of this step
	double sum;
	double sums[STEPS];		// of the last steps
	size_t steps;
	//
	// The mean power of each 0.4 s
	//
	double *blocks;
	size_t count;
	size_t cap;
	float peak;
};

// BS.1770 has the filters for 48 kHz only. These are the analogue ones that they were made from, as
// libebur128 (github.com/jiixyj/libebur128) and others have them: a shelf that raises high sounds by 4 dB, and
// a high-pass.
static void make_filter(struct loudness *l, double rate)
{
	const double high = pow(10, 3.999843853973347 / 20);
	const double middle = pow(high, 0.4996667741545416);
	double k = tan(PI * 1681.974450955533 / rate);
	double q = 0.7071752369554196;
	double d = 1 + k / q + k * k;
	const double sb[3] = { (high + middle * k / q + k * k) / d, 2 * (k * k - high) / d, (high - middle * k / q + k * k) / d };
	const double sa[3] = { 1, 2 * (k * k - 1) / d, (1 - k / q + k * k) / d };
	double pb[3] = { 1, -2, 1 };
	double pa[3] = { 1, 0, 0 };

	k = tan(PI * 38.13547087602444 / rate);
	q = 0.5003270373238773;
	d = 1 + k / q + k * k;
	pa[1] = 2 * (k * k - 1) / d;
	pa[2] = (1 - k / q + k * k) / d;
	// Both as one filter.
	for (size_t i = 0; i < 3; i++) {
		for (size_t j = 0; j < 3; j++) {
			l->b[i + j] += sb[i] * pb[j];
			l->a[i + j] += sa[i] * pa[j];
		}
	}
}

struct loudness *loudness_new(uint32_t rate)
{
	struct loudness *l = calloc(1, sizeof(*l));

	if (!l)
		return NULL;
	make_filter(l, rate);
	l->step = ((size_t)rate + 5) / 10;
	return l;
}

void loudness_free(struct loudness *l)
{
	if (l)
		free(l->blocks);
	free(l);
}

// The sum of the squares of both channels after the filter.
static double power(const double b[5], const double a[5], double past[4][2], const float *samples, size_t frames)
{
	double p[4][2];
	double sum[2] = { 0 };

	memcpy(p, past, sizeof(p));
	for (size_t i = 0; i < frames; i++) {
		for (size_t c = 0; c < 2; c++) {
			// The last value comes last: all else can be worked out before it is there.
			const double v = (double)samples[2 * i + c] - a[4] * p[3][c] - a[3] * p[2][c] - a[2] * p[1][c] - a[1] * p[0][c];
			const double y = b[0] * v + b[1] * p[0][c] + b[2] * p[1][c] + b[3] * p[2][c] + b[4] * p[3][c];

			p[3][c] = p[2][c];
			p[2][c] = p[1][c];
			p[1][c] = p[0][c];
			p[0][c] = v;
			sum[c] += y * y;
		}
	}
	memcpy(past, p, sizeof(p));
	return sum[0] + sum[1];
}

static bool end_step(struct loudness *l)
{
	double sum = 0;

	l->sums[l->steps++ % STEPS] = l->sum;
	l->sum = 0;
	l->done = 0;
	if (l->steps < STEPS)
		return true;
	if (l->count == l->cap) {
		const size_t cap = l->cap ? 2 * l->cap : 1024;
		double *blocks = realloc(l->blocks, cap * sizeof(*blocks));

		if (!blocks)
			return false;
		l->blocks = blocks;
		l->cap = cap;
	}
	for (size_t i = 0; i < STEPS; i++)
		sum += l->sums[i];
	l->blocks[l->count++] = sum / (double)(STEPS * l->step);
	return true;
}

bool loudness_feed(struct loudness *l, const float *samples, size_t frames)
{
	for (size_t i = 0; i < 2 * frames; i++) {
		const float size = fabsf(samples[i]);

		l->peak = size > l->peak ? size : l->peak;
	}
	// A rate this low has no steps.
	if (l->step == 0)
		return true;
	while (frames > 0) {
		const size_t left = l->step - l->done;
		const size_t now = frames < left ? frames : left;

		l->sum += power(l->b, l->a, l->past, samples, now);
		samples += 2 * now;
		frames -= now;
		l->done += now;
		if (l->done == l->step && !end_step(l))
			return false;
	}
	return true;
}

static double level(double power)
{
	return -0.691 + 10 * log10(fmax(power, 1e-300));
}

// The mean of the blocks that have at least this power. 0 when there are none.
static double mean_from(const struct loudness *l, double least)
{
	double sum = 0;
	size_t count = 0;

	for (size_t i = 0; i < l->count; i++) {
		if (l->blocks[i] >= least) {
			sum += l->blocks[i];
			count++;
		}
	}
	return count ? sum / (double)count : 0;
}

double loudness_level(const struct loudness *l)
{
	// Blocks under -70 LUFS are silence. Those 10 under the mean of the others do not count either.
	const double quiet = pow(10, (-70 + 0.691) / 10);
	const double mean = mean_from(l, quiet);

	if (mean == 0)
		return -INFINITY;
	return level(mean_from(l, fmax(quiet, mean / 10)));
}

float loudness_peak(const struct loudness *l)
{
	return l->peak;
}
