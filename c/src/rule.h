#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "stored.h"
#include "text.h"

//
// Which tracks are in an intelligent playlist
//

struct rule_track {
	struct text title;
	struct text path;				// its file name is the title when there is none
	struct text artist;
	struct text album;
	struct text album_artist;
	struct text genre;
	struct text label;
	struct text remixer;
	struct text original_artist;
	struct text composer;
	struct text comments;
	struct text mix_name;
	struct text grouping;
	struct text file_type;
	struct text date_added;			// 2026-11-10, also with a time behind it
	struct text release_date;
	double bpm;
	double duration;				// s
	int32_t year;
	int32_t key;					// see key_name.h
	uint32_t bitrate;
	uint32_t sample_rate;
	uint32_t play_count;
	uint8_t rating;
	uint8_t color;
	const int64_t *tags;
	size_t tag_count;
};

// A rule that is ready to be compared with many tracks
struct rule {
	bool all;
	struct buf conditions;
	struct buf texts;
	struct buf scratch;
};

// `today` is a day as rule_day() gives it. False without memory. `r` must be zeroed, and freed in any case.
bool rule_start(struct rule *r, const struct stored_rule *s, int64_t today);
void rule_free(struct rule *r);

// A rule without conditions has no tracks.
bool rule_has(struct rule *r, const struct rule_track *t);

// The number of a day, with the first of January of the year 1 as 1. False when the text does not begin with a date.
bool rule_day(struct text date, int64_t *day);
