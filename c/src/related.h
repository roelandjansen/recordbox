#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// How well tracks go with another one, for Track Suggestion. Every score is from 0 to 1.
//

struct related_track {
	struct text title;
	struct text artist;
	struct text remixer;
	struct text original_artist;
	struct text label;
	struct text album;
	struct text genre;
	struct text release_date;	// used when there is no year
	double bpm;
	int32_t key;				// 0 to 11 minor or 12 to 23 major, each in the order of the key wheel; else none
	int32_t year;
	const int64_t *tags;
	size_t tag_count;
	double sound[4];			// of related_sound
	bool has_sound;
	bool matched;				// the user said that they go together
};

struct related_scores {
	double rank;				// the others together and how well the two mix; 1 more when `matched`
	double era;
	double mood;
	double association;			// the same artists, label, album or genre
};

// The names of the artists of a track, each once
struct related_names {
	struct buf text;
	struct buf list;			// of struct text
};

// The track that the others are compared with. Its tags must stay where they are.
struct related {
	struct related_names names;
	struct related_names other;	// of the track it is compared with
	struct text texts[4];		// title, label, album and genre, ready to be compared
	struct buf memory;
	struct buf scratch;
	double bpm;
	int32_t key;
	int32_t year;
	const int64_t *tags;
	size_t tag_count;
	double sound[4];
	bool has_sound;
};

// False without memory. `r` must be zeroed, and freed in any case.
bool related_start(struct related *r, const struct related_track *source);
struct related_scores related_compare(struct related *r, const struct related_track *t);
void related_free(struct related *r);

// What a track sounds like, from its preview: for each column 8 levels, the last four of them the average of all, the
// low, the middle and the high sounds. Gives the shares of these three and how much the level changes. False when it is
// silent.
bool related_sound(const uint8_t *levels, size_t columns, double sound[4]);
