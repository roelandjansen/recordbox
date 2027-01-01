#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// What several parts of the library do with files. False on an error, with the reason in errno.
//

// Writes all of it to an open file.
bool files_write(int fd, const void *data, size_t len);

// So that what was made or renamed in a folder is there after a power cut.
bool files_sync_folder(const char *path);
