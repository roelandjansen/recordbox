// Copyright (c) 2019-2022 The Project Symphonia Developers.
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
// distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "unmix.h"

//
// Vorbis. After symphonia-codec-vorbis 0.5.5, and with the same samples. Only for sound_read_ogg.c.
//

#define VORBIS_CHANNELS 8
#define VORBIS_BLOCK_MAX 4096

struct vorbis_book;
struct vorbis_floor;
struct vorbis_residue;
struct vorbis_mapping;

struct vorbis {
	uint32_t rate;
	unsigned channels;
	unsigned sizes[2];			// the short and the long block: how many numbers a spectrum has
	//
	// What the third packet says
	//
	struct vorbis_book *books;
	struct vorbis_floor *floors;
	struct vorbis_residue *residues;
	struct vorbis_mapping *mappings;
	unsigned book_count;
	unsigned floor_count;
	unsigned residue_count;
	unsigned mapping_count;
	struct {
		bool wide;
		unsigned mapping;
	} modes[64];
	unsigned mode_count;
	struct unmix unmix[2];
	float windows[2][VORBIS_BLOCK_MAX];
	//
	// Sound
	//
	int before;				// whether the last block was a long one; -1 when there was none
	float floor[VORBIS_CHANNELS][VORBIS_BLOCK_MAX];
	float residue[VORBIS_CHANNELS][VORBIS_BLOCK_MAX];
	float rest[VORBIS_CHANNELS][VORBIS_BLOCK_MAX];
	float out[VORBIS_CHANNELS][VORBIS_BLOCK_MAX];
	float *mixed;				// all channels one after the other, and the classes of their parts
	uint8_t *classes;
};

// The first packet says what the sound is, the third one how it is written down. False for what cannot be read.
bool vorbis_begin(struct vorbis *v, const uint8_t *data, size_t len);
bool vorbis_setup(struct vorbis *v, const uint8_t *data, size_t len);

// How many frames a packet gives when the block before it was `before`, which becomes this one
unsigned vorbis_length(const struct vorbis *v, const uint8_t *data, size_t len, int *before);

// The sound of a packet goes to `out`: vorbis_length() frames. False when it is damaged.
bool vorbis_decode(struct vorbis *v, const uint8_t *data, size_t len);

void vorbis_free(struct vorbis *v);
