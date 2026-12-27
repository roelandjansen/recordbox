#include "waveform.h"

#include <math.h>
#include <stdbool.h>

#define PI 3.14159265358979323846

#define LOW 200.0
#define HIGH 2500.0

#define BANDS 3

// The same filter for each band, with other numbers.
struct filter {
	double b0[BANDS];
	double b1[BANDS];
	double b2[BANDS];
	double a1[BANDS];
	double a2[BANDS];
	double z1[BANDS];
	double z2[BANDS];
};

// A low-pass or high-pass of 12 dB per octave, from R. Bristow-Johnson's "Audio EQ Cookbook".
static void set_filter(struct filter *f, size_t band, bool high, double freq, double rate)
{
	const double w = 2 * PI * freq / rate;
	const double c = cos(w);
	const double alpha = sin(w) / (2 * 0.707);
	const double a0 = 1 + alpha;
	const double b1 = high ? -(1 + c) : 1 - c;

	f->b0[band] = fabs(b1) / 2 / a0;
	f->b1[band] = b1 / a0;
	f->b2[band] = f->b0[band];
	f->a1[band] = -2 * c / a0;
	f->a2[band] = (1 - alpha) / a0;
}

static void run_filter(struct filter *f, double v[BANDS])
{
	for (size_t k = 0; k < BANDS; k++) {
		const double x = v[k];
		const double y = f->b0[k] * x + f->z1[k];

		f->z1[k] = f->b1[k] * x - f->a1[k] * y + f->z2[k];
		f->z2[k] = f->b2[k] * x - f->a2[k] * y;
		v[k] = y;
	}
}

size_t waveform_columns(size_t count, double rate)
{
	return rate > 0 ? (size_t)ceil((double)count / (rate / WAVEFORM_RATE)) : 0;
}

static uint8_t to_byte(double v)
{
	return (uint8_t)(v < 255 ? v : 255);
}

void waveform_make(const float *samples, size_t count, double rate, struct waveform_column *out)
{
	const double hop = rate / WAVEFORM_RATE;
	const size_t columns = waveform_columns(count, rate);
	struct filter first = { 0 };
	struct filter second = { 0 };
	size_t at = 0;

	// Low and high go twice through the same filter. What is between goes once through each.
	set_filter(&first, 0, false, LOW, rate);
	set_filter(&second, 0, false, LOW, rate);
	set_filter(&first, 1, true, LOW, rate);
	set_filter(&second, 1, false, HIGH, rate);
	set_filter(&first, 2, true, HIGH, rate);
	set_filter(&second, 2, true, HIGH, rate);
	for (size_t i = 1; i <= columns; i++) {
		const double edge = (double)i * hop;
		size_t end = edge < (double)count ? (size_t)edge : count;
		double peak[1 + BANDS] = { 0 };
		double sum[1 + BANDS] = { 0 };
		size_t size;

		// The first sample of the next column is the first one that is not in this one by this division.
		if (end < count && (double)end / hop < (double)i)
			end++;
		size = end > at ? end - at : 1;
		for (; at < end; at++) {
			double v[1 + BANDS];

			for (size_t k = 0; k <= BANDS; k++)
				v[k] = (double)samples[at];
			run_filter(&first, v + 1);
			run_filter(&second, v + 1);
			for (size_t k = 0; k <= BANDS; k++) {
				const double level = fabs(v[k]);

				peak[k] = level > peak[k] ? level : peak[k];
				sum[k] += v[k] * v[k];
			}
		}
		for (size_t k = 0; k <= BANDS; k++) {
			out[i - 1].peak[k] = to_byte((double)roundf((float)peak[k] * 255));
			out[i - 1].mean[k] = to_byte(round(sqrt(sum[k] / (double)size) * 510));
		}
	}
}
