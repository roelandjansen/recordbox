#pragma once

#include <stdbool.h>

#include "buf.h"
#include "text.h"

//
// The folders of the user, as the desktop has them. These add a path, and are false when there is none.
//

bool folders_home(struct buf *out);

// Where programs keep their data
bool folders_data(struct buf *out);

// One of those that a user can move or rename: "MUSIC", "VIDEOS", "DOCUMENTS", "DESKTOP" and so on. False when it was
// switched off, or the desktop has none.
bool folders_user(struct buf *out, const char *which);

// The same, from the settings of the desktop as they are written
bool folders_read(struct buf *out, struct text settings, struct text home, const char *which);
