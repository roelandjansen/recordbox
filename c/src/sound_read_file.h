#pragma once

#include <stddef.h>
#include <stdint.h>

// Only for the files with "sound_read" in their name: how many bytes there are at this place, up to `len`
size_t sound_read_at(int fd, uint64_t at, void *out, size_t len);
