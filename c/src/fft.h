#pragma once

#include <stdbool.h>
#include <stddef.h>

//
// Discrete Fourier transform of complex numbers in single precision, for lengths that are powers of two.
//

struct fft {
	size_t size;
	float *cos;				// for each stage in turn: 1, 2, 4 ... size / 2 numbers
	float *sin;
	size_t *place;			// where each number goes first
};

// False when the size is not a power of two, or without memory. The struct can be freed in any case.
bool fft_init(struct fft *f, size_t size);
void fft_free(struct fft *f);

// Transforms from `re` and `im` to `out_re` and `out_im`, which must be other memory. For the inverse, not
// divided by the size, exchange the two parts of both.
void fft_run(const struct fft *f, const float *re, const float *im, float *out_re, float *out_im);
