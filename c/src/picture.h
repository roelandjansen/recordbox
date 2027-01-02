#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"

//
// Pictures: the artwork of tracks and playlists. These functions are false when it did not work; the picture is then empty.
//

struct picture {
	uint32_t width;
	uint32_t height;
	struct buf pixels;		// 4 bytes each: red, green, blue, and how opaque; the upper row first
};

void picture_free(struct picture *p);

// Reads a JPEG or PNG file, whatever its name says
bool picture_read(const uint8_t *data, size_t len, struct picture *p);
bool picture_read_file(const char *path, struct picture *p);

//
// Other sizes
//

// As large as fits in this, with its own shape
bool picture_fit(const struct picture *from, uint32_t width, uint32_t height, struct picture *to);

// Exactly this large. What sticks out at two sides is left out.
bool picture_fill(const struct picture *from, uint32_t width, uint32_t height, struct picture *to);

//
// Files. What is not opaque is written as if it were.
//

// `quality` is from 1 to 100. At most 65535 pixels wide and high.
bool picture_write_jpeg(const struct picture *p, int quality, struct buf *out);

// Not packed, so this is for pictures of the tests. This one has what is not opaque.
bool picture_write_png(const struct picture *p, struct buf *out);
