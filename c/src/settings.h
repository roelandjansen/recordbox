#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"

//
// The player settings in the PIONEER folder of a drive ("My Settings"): four files, each with a
// header, one byte per setting and a checksum.
//

enum settings_file {
	SETTINGS_MY = 0,
	SETTINGS_MY2 = 1,
	SETTINGS_DEVICE = 2,
	SETTINGS_MIXER = 3,
	SETTINGS_FILES = 4,
};

#define SETTINGS_MAX 52

// The bytes of each file, without header and checksum. What they mean is listed in
// app/src/export/settings_fields.rs.
struct settings {
	uint8_t values[SETTINGS_FILES][SETTINGS_MAX];
};

// rekordbox's defaults.
void settings_init(struct settings *s);

const char *settings_file_name(enum settings_file file);

// Takes the bytes of a file; false, with nothing changed, when it is damaged.
bool settings_read(struct settings *s, enum settings_file file, const uint8_t *data, size_t len);

// Takes only the bytes whose meaning is not known, so that they stay as they are on a drive.
bool settings_keep_unknown(struct settings *s, enum settings_file file, const uint8_t *data, size_t len);

void settings_write(struct buf *out, const struct settings *s, enum settings_file file);
