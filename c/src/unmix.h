// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <stdint.h>

//
// From a spectrum to sound (the inverse MDCT), for AAC and Vorbis. After symphonia-core 0.5.5, and with the same numbers.
//

#define UNMIX_MAX 4096

struct complex {
	float re;
	float im;
};

// The tables for one size
struct unmix {
	unsigned size;				// of the Fourier transform: half of the numbers that go in
	struct complex turns[UNMIX_MAX / 2];
	uint16_t places[UNMIX_MAX / 2];
};

// `count` is how many numbers go in: a power of two from 32 to UNMIX_MAX
void unmix_begin(struct unmix *u, unsigned count, double scale);

// Twice as many numbers come out.
void unmix_do(const struct unmix *u, const float *in, float *out);
