#pragma once

#include <float.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"
#include "xml.h"

//
// The project files of EDIT mode (".rbep"): one track, and how it was cut. rekordbox reads and writes them too. Places
// are in beats, or milliseconds where that is said.
//

// The end of a cue that is no loop
#define EDIT_NO_LOOP (-DBL_MAX)

// Some of the items of a list
struct edit_part {
	size_t first;
	size_t count;
};

struct edit_section {
	double start;
	double end;
	double value;				// of a position: where it starts in the song. Or its tempo, or 0 for silence and else 1
	double value_end;			// of a position: where it ends in the song
};

struct edit_cue {
	int32_t id;
	double start;
	double end;
	int64_t library_id;
	int32_t status;
	uint8_t color;
	uint8_t color_table;
	int32_t loop_numerator;
	int32_t loop_denominator;
	struct text comment;
};

struct edit_censor {
	double start;
	double end;
	int32_t id;
	uint8_t effect;
	bool on;
	struct edit_part parameters;
};

struct edit_score {
	int32_t bar_offset;
	double beats;				// its length; only for writing

	//
	// Parts of `sections`
	//
	struct edit_part position;
	struct edit_part volume;
	struct edit_part tempo;

	//
	// Parts of `cues` and `censors`
	//
	struct edit_part hot_cues;
	struct edit_part memory_cues;
	struct edit_part censors;
};

struct edit_palette {
	uint32_t id;
	struct text name;
	struct edit_score score;
};

// A beat of the track, in the song that was not cut
struct edit_beat {
	double tempo;
	double ms;
};

struct edit_file {
	double version;
	int32_t quantize;

	//
	// The track
	//
	int64_t track;
	struct text uuid;
	struct text title;
	struct text artist;
	struct text album;
	struct text path;

	//
	// Its beats
	//
	double length_ms;
	double tempo;
	int32_t bar_offset;			// with the beats before the first; only for writing
	int32_t first_bar;			// among `beats`
	const struct edit_beat *beats;
	size_t beat_count;

	//
	// What was made of it
	//
	struct edit_score score;
	const struct edit_palette *palettes;	// in their order
	size_t palette_count;

	//
	// The lists that the scores have their parts of
	//
	const struct edit_section *sections;
	const struct edit_cue *cues;
	const struct edit_censor *censors;
	const int32_t *parameters;
};

struct edit_reading {
	struct edit_file file;
	struct xml xml;
	struct buf memory[7];
};

// False when it is no complete project, or has places that no track has. The sections may still not fit together. `r` must be zeroed, and freed in any
// case.
bool edit_file_read(struct text xml, struct edit_reading *r);
void edit_file_free(struct edit_reading *r);

void edit_file_write(struct buf *out, const struct edit_file *f);
