#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// What several parts of the library do with files. False on an error, with the reason in errno.
//

// Writes all of it to an open file.
bool files_write(int fd, const void *data, size_t len);

// So that what was made or renamed in a folder is there after a power cut.
bool files_sync_folder(const char *path);

// A path of up to three parts, one behind the other. In `out` there is a 0 behind it, which does not count in its length.
bool files_path(struct buf *out, struct text a, struct text b, struct text c);

// Makes the folders of a path that are not there; with `last` also what is behind the last "/". The path is the same
// again afterwards.
bool files_make_folders(char *path, bool last);

// Whether there is anything with this name, also a link that leads nowhere.
bool files_there(const char *path);

// Gives a file its name, when nothing has that yet (else errno is EEXIST).
bool files_publish(const char *from, const char *to);

// Whether its name is that of music.
bool files_is_music(struct text path);

// Opens a new file beside the one at `path`, which is to get that name when it is complete. `partial` gets its path.
int files_open_partial(const char *path, struct buf *partial);

// Writes a file, or puts it in the place of the one that is there, which stays as it is when that fails.
bool files_save(const char *path, const void *data, size_t len);

// Writes a new file with the first free name of `base``end`, `base`(1)`end`, `base`(2)`end` ... `path` gets its path.
bool files_save_new(struct buf *path, struct text base, struct text end, const void *data, size_t len);
