#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"

// Unpacks zlib data (RFC 1950 and 1951), up to `max` bytes. The checksum is not looked at. False when
// the data is damaged or not complete.
bool zlib_unpack(struct buf *out, const uint8_t *data, size_t len, size_t max);

// The same without the two bytes that zlib has before it, as in a zip file.
bool deflate_unpack(struct buf *out, const uint8_t *data, size_t len, size_t max);
