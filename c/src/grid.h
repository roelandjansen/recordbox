#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "analysis.h"
#include "anlz.h"
#include "buf.h"

//
// The beat grid of a track, read from its analysis files.
//

struct grid {
	struct analysis_beat *beats;
	size_t count;
	uint32_t bar_start;		// the beat chosen as start of bar 1, from 1; 0: none chosen
};

// Reads the grid of a .DAT file. The .EXT file adds the microseconds within each millisecond and the
// start of bar 1, when it is about the same beats; it can be empty. ANLZ_ERR_BEATS when there is no
// grid, or one that goes back in time. `grid` must be zeroed, and freed in any case.
enum anlz_status grid_read(struct grid *grid, struct analysis_bytes ext, struct analysis_bytes dat);

// The same for the .DAT file at a path, and the .EXT file beside it. Only the sections that are
// needed are read, not the waveforms.
enum anlz_status grid_load(struct grid *grid, const char *dat_path);

void grid_free(struct grid *grid);

//
// PQT2, the section of the .EXT file
//

#define GRID_EXT_HEADER 56
#define GRID_EXT_BAR 48

enum grid_ext {
	GRID_EXT_OTHER = 0,		// about other beats, or damaged
	GRID_EXT_BAR_ONLY,		// nothing but the start of bar 1
	GRID_EXT_FULL,
};

// Compares a section with the one that anlz_beats_ext_write() makes for `count` beats.
enum grid_ext grid_ext_kind(const struct anlz_section *s, const struct buf *made, size_t count);
