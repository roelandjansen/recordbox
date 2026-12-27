#include "fft.h"

#include <math.h>
#include <stdlib.h>

#define PI 3.14159265358979323846

bool fft_init(struct fft *f, size_t size)
{
	size_t at = 0;

	*f = (struct fft){ .size = size };
	if (size == 0 || (size & (size - 1)) != 0)
		return false;
	f->cos = calloc(size, sizeof(*f->cos));
	f->sin = calloc(size, sizeof(*f->sin));
	f->place = calloc(size, sizeof(*f->place));
	if (!f->cos || !f->sin || !f->place)
		return false;
	for (size_t half = 1; half < size; half *= 2) {
		for (size_t i = 0; i < half; i++, at++) {
			const double angle = -PI * (double)i / (double)half;

			f->cos[at] = (float)cos(angle);
			f->sin[at] = (float)sin(angle);
		}
	}
	// The bits of the index in reverse.
	for (size_t i = 1; i < size; i++)
		f->place[i] = f->place[i / 2] / 2 + (i % 2 ? size / 2 : 0);
	return true;
}

void fft_free(struct fft *f)
{
	free(f->cos);
	free(f->sin);
	free(f->place);
	*f = (struct fft){ 0 };
}

static void butterflies(float *restrict re, float *restrict im, float *restrict re2, float *restrict im2, const float *restrict c, const float *restrict s, size_t count)
{
	for (size_t i = 0; i < count; i++) {
		const float r = re2[i] * c[i] - im2[i] * s[i];
		const float j = re2[i] * s[i] + im2[i] * c[i];

		re2[i] = re[i] - r;
		im2[i] = im[i] - j;
		re[i] += r;
		im[i] += j;
	}
}

void fft_run(const struct fft *f, const float *re, const float *im, float *out_re, float *out_im)
{
	size_t at = 0;

	for (size_t i = 0; i < f->size; i++) {
		out_re[i] = re[f->place[i]];
		out_im[i] = im[f->place[i]];
	}
	for (size_t half = 1; half < f->size; at += half, half *= 2) {
		for (size_t i = 0; i < f->size; i += 2 * half)
			butterflies(out_re + i, out_im + i, out_re + i + half, out_im + i + half, f->cos + at, f->sin + at, half);
	}
}
