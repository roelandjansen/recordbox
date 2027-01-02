// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "unmix.h"

#include <math.h>
#include <pthread.h>

#define PI 3.14159265358979323846
#define ROOT_HALF 0.707106781186547524400844362104849039f
#define STEPS 11

static struct complex circle[STEPS + 1][UNMIX_MAX / 4];	// for each size of the Fourier transform

static void make_circle(void)
{
	for (unsigned bits = 1; bits <= STEPS; bits++) {
		const unsigned half = 1u << (bits - 1);

		for (unsigned k = 0; k < half; k++)
			circle[bits][k] = (struct complex){ (float)cos(PI / half * k), -(float)sin(PI / half * k) };
	}
}

void unmix_begin(struct unmix *u, unsigned count, double scale)
{
	static pthread_once_t once = PTHREAD_ONCE_INIT;
	const unsigned bits = (unsigned)__builtin_ctz(count / 2);

	pthread_once(&once, make_circle);
	scale = sqrt(scale);
	u->size = count / 2;
	for (unsigned i = 0; i < u->size; i++) {
		const double angle = PI / count * (0.125 + i);
		unsigned place = 0;

		for (unsigned k = 0; k < bits; k++)
			place |= (i >> k & 1) << (bits - 1 - k);
		u->turns[i] = (struct complex){ (float)(scale * cos(angle)), (float)(scale * sin(angle)) };
		u->places[i] = (uint16_t)place;
	}
}

// One pair of numbers in a step of the Fourier transform: `q` has been turned already.
static void cross(struct complex *p, struct complex *q, struct complex turned)
{
	*q = (struct complex){ p->re - turned.re, p->im - turned.im };
	*p = (struct complex){ p->re + turned.re, p->im + turned.im };
}

static struct complex turn(struct complex v, struct complex by)
{
	return (struct complex){ v.re * by.re - v.im * by.im, v.re * by.im + v.im * by.re };
}

static void fourier(struct complex *x, unsigned count)
{
	for (unsigned size = 2, bits = 1; size <= count; size *= 2, bits++) {
		const unsigned half = size / 2;
		const struct complex *const turns = circle[bits];

		if (size > 32) {
			for (unsigned at = 0; at < count; at += size) {
				for (unsigned k = 0; k < half; k++)
					cross(&x[at + k], &x[at + half + k], turn(x[at + half + k], turns[k]));
			}
			continue;
		}
		// (For these the turns by an eighth are written out, as in symphonia: that gives the same last bits.)
		for (unsigned k = 0; k < half; k++) {
			for (unsigned at = k; at < count; at += size) {
				struct complex v = x[at + half];
				const float a = ROOT_HALF * v.re;
				const float b = ROOT_HALF * v.im;

				if (8 * k == size)
					v = (struct complex){ a + b, b - a };
				else if (4 * k == size)
					v = (struct complex){ v.im, -v.re };
				else if (8 * k == 3 * size)
					v = (struct complex){ b - a, -a - b };
				else if (k)
					v = turn(v, turns[k]);
				cross(&x[at], &x[at + half], v);
			}
		}
	}
}

void unmix_do(const struct unmix *u, const float *in, float *out)
{
	const unsigned n = u->size;
	struct complex x[UNMIX_MAX / 2];
	float *const parts[4] = { out, out + n, out + 2 * n, out + 3 * n };

	for (unsigned i = 0; i < n; i++) {
		const float even = in[2 * i];
		const float odd = -in[2 * n - 1 - 2 * i];
		const struct complex w = u->turns[i];

		x[u->places[i]] = (struct complex){ odd * w.im - even * w.re, odd * w.re + even * w.im };
	}
	fourier(x, n);
	for (unsigned i = 0; i < n; i++) {
		const struct complex w = u->turns[i];
		const float re = w.re * x[i].re + w.im * x[i].im;
		const float im = w.im * x[i].re - w.re * x[i].im;

		if (i < n / 2) {
			const unsigned up = 2 * i;
			const unsigned down = n - 1 - up;

			parts[0][down] = -im;
			parts[1][up] = im;
			parts[2][down] = re;
			parts[3][up] = re;
		} else {
			const unsigned up = 2 * i - n;
			const unsigned down = n - 1 - up;

			parts[0][up] = -re;
			parts[1][down] = re;
			parts[2][up] = im;
			parts[3][down] = im;
		}
	}
}
