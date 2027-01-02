// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// One frame of MP3 (MPEG 1, 2 and 2.5, layer 3). After symphonia-bundle-mp3 0.5.5, and with the same samples. Only for
// sound_read_mp3.c.
//

#define MP3_BLOCK_MAX 1152

// What the four bytes at the start of a frame say
struct mp3_head {
	unsigned version;			// 1, 2, or 3 for 2.5
	unsigned layer;
	unsigned channels;
	unsigned rate_index;			// 0 to 8: 44100, 48000, 32000, the halves of these, and the quarters
	uint32_t rate;
	uint32_t frames;
	size_t size;				// of the whole frame, in bytes
	bool sum;				// 16 bits with a check sum follow
	bool middle;				// the channels are (left + right) and (left - right) where that is better
	bool intensity;				// the high sounds of both channels are one, and how loud it is in each
};

// False when it is not the start of a frame, or of one that cannot be read.
bool mp3_head_read(struct mp3_head *h, const uint8_t *s);

// How many bytes come between the head (with its sum) and the sound
size_t mp3_side_size(const struct mp3_head *h);

struct mp3 {
	//
	// The sound of a frame can begin in the ones before it: what there still is of these
	//
	uint8_t stock[2048];
	size_t stock_len;
	size_t stock_used;
	//
	// What the last block left behind, for each channel
	//
	float overlap[2][32][18];
	float history[2][16][64];
	unsigned newest[2];
	//
	// The sound of a frame, for each channel
	//
	float spectrum[2][576];
	float out[2][MP3_BLOCK_MAX];
};

// The sound of a frame: `data` is all of it. False when it is damaged.
bool mp3_decode(struct mp3 *m, const struct mp3_head *h, const uint8_t *data);
