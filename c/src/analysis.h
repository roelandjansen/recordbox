#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "anlz.h"
#include "buf.h"
#include "text.h"

//
// The analysis of one track, as the three files a player reads: beat grid, cues, waveforms,
// phrases and vocals. Times are in microseconds; the files hold whole milliseconds, and for
// some fields the rest as well.
//

enum analysis_file {
	ANALYSIS_DAT = 0,
	ANALYSIS_EXT = 1,
	ANALYSIS_2EX = 2,
	ANALYSIS_FILES = 3,
};

struct analysis_beat {
	uint64_t us;
	double bpm;
	uint8_t beat;			// place in the bar, 1-4
};

#define CUE_MEMORY (-1)
#define HOT_CUES 8

struct analysis_cue {
	int slot;			// hot cue 0-7 (A-H), or CUE_MEMORY
	uint64_t start_us;
	uint64_t end_us;		// a loop when it is after the start
	uint8_t color;			// memory cue: track colour, 0-8; hot cue: palette, 1-64 or 0
	bool active_loop;
	struct text comment;
};

struct analysis_cues {
	struct analysis_cue *list;
	size_t count;
	struct buf comments;		// the texts of the comments
};

#define WAVE_BLUE 400
#define WAVE_SMALL 100
#define WAVE_COLUMNS 1200

// Waveforms, encoded as the files hold them. The detailed ones have 150 columns per second.
struct analysis_wave {
	//
	// Whole track
	//
	const uint8_t *blue;		// WAVE_BLUE bytes
	const uint8_t *small;		// WAVE_SMALL bytes
	const uint8_t *rgb;		// WAVE_COLUMNS of 6 bytes
	const uint8_t *bands;		// WAVE_COLUMNS of 3 bytes: low, mid, high

	//
	// Detailed
	//
	const uint8_t *blue_detail;	// `blue_count` bytes
	size_t blue_count;
	const uint8_t *rgb_detail;	// `detail_count` of 2 bytes
	const uint8_t *bands_detail;	// `detail_count` of 3 bytes
	size_t detail_count;

	//
	// Gain of the low, mid and high band
	//
	uint16_t gain[3];
};

struct analysis_bytes {
	const uint8_t *data;
	size_t len;
};

struct analysis {
	struct text path;		// of the track, on the drive
	uint64_t samples;		// length of the decoded track

	//
	// Beat grid
	//
	const struct analysis_beat *beats;
	size_t beat_count;
	uint32_t bar_start;		// the beat chosen as start of bar 1, from 1; 0: none chosen

	const struct analysis_cue *cues;
	size_t cue_count;

	//
	// Sections made for this track, for what the files below do not have. `phrases` is a PSSI
	// section, masked or not; `vocals` a PVDI section in the form a drive has.
	//
	const struct analysis_wave *wave;
	struct analysis_bytes phrases;
	struct analysis_bytes vocals;

	//
	// rekordbox's own analysis of the same audio, which goes before all else. Its beat grid
	// and phrases are used only when the grid was not changed since.
	//
	struct analysis_bytes rekordbox[ANALYSIS_FILES];
	bool grid_same;

	//
	// The track's files that are on the drive now: their waveforms and vocals are used, and
	// sections that are not known stay. A damaged file is ignored.
	//
	struct analysis_bytes drive[ANALYSIS_FILES];
};

// Builds the three files. Each `out` must be empty; they must be freed in any case.
// ANLZ_ERR_WAVE means that a waveform is in none of the sources.
enum anlz_status analysis_write(struct buf out[ANALYSIS_FILES], const struct analysis *a);

// The cues in a track's files: those of the .EXT file, which have names and colours, or else
// those of the .DAT file. Which loops are active is in the .DAT file only. `cues` must be zeroed,
// and freed in any case.
enum anlz_status analysis_read_cues(struct analysis_cues *cues, struct analysis_bytes ext, struct analysis_bytes dat);
void analysis_free_cues(struct analysis_cues *cues);

// Appends the folder on the drive for the analysis of the track at `path` (as it is in the
// database, from "/Contents" on): "/PIONEER/USBANLZ/P016/0000875E". Some players work out the
// folder themselves, so it has to be this one.
enum anlz_status analysis_folder(struct buf *out, struct text path);

// A code for what the cues are, in whole milliseconds; the app keeps it to see whether cues were
// changed on a player. 16 characters and a NUL.
#define CUES_CODE 17

bool analysis_cues_code(char code[CUES_CODE], const struct analysis_cues *cues);

// The code that cues of the computer get once they are on a drive, where hot cues without a colour
// have one, and there are no more than eight.
bool analysis_cues_code_written(char code[CUES_CODE], const struct analysis_cue *list, size_t count);
