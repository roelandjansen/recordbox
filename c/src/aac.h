// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// One block of AAC (the "low complexity" kind, which music files have), with one or two channels. After
// symphonia-codec-aac 0.5.5, and with the same samples. Only for sound_read_aac.c.
//

#define AAC_BLOCK 1024
#define AAC_BANDS 64
#define AAC_WINDOWS 8

enum aac_shape {
	AAC_LONG,
	AAC_START,				// between a long and a short one
	AAC_SHORT,				// eight short ones
	AAC_STOP,
};

// A filter over the samples of a few bands
struct aac_filter {
	unsigned length;
	unsigned order;
	bool down;
	float factors[20];
};

struct aac_channel {
	//
	// The windows of the block
	//
	enum aac_shape shape;
	bool kaiser;				// the kind of window, else a sine
	bool kaiser_before;
	bool same_group[AAC_WINDOWS];		// the next window belongs to the group of this one
	unsigned starts[AAC_WINDOWS + 1];	// of the groups
	unsigned groups;
	unsigned windows;
	unsigned bands;
	//
	// What the bands have
	//
	uint8_t books[AAC_WINDOWS][AAC_BANDS];
	float scales[AAC_WINDOWS][AAC_BANDS];
	//
	// A few single samples that are louder
	//
	unsigned pulses;			// 0 for none
	unsigned pulse_band;
	uint8_t pulse_steps[4];
	uint8_t pulse_sizes[4];
	//
	// Filters
	//
	unsigned filter_counts[AAC_WINDOWS];
	struct aac_filter filters[AAC_WINDOWS][4];
	//
	// Sound
	//
	float spectrum[AAC_BLOCK];
	float rest[AAC_BLOCK];			// what the last block left behind
};

struct aac {
	unsigned kind;				// of the rate: 0 for 96000 to 11 for 8000
	unsigned channels;
	struct aac_channel channel[2];
	uint32_t noise[2];
	float out[2][AAC_BLOCK];
};

void aac_begin(struct aac *a, uint32_t rate, unsigned channels);

// The sound of a block goes to `out`. False when it is damaged.
bool aac_decode(struct aac *a, const uint8_t *data, size_t len);
