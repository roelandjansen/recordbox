#pragma once

#include <stdbool.h>

#include "buf.h"
#include "text.h"

//
// What the app asks of the desktop. These wait for other programs, so the first two belong on a thread of their own.
//

// Opens a file, a folder or an address with the program that the desktop has for it.
bool desktop_open(const char *target);

// Shows a file in the file manager, selected where that can be done; else its folder is opened.
bool desktop_show(const char *path);

// Adds a path as "file://...", with everything but plain characters escaped, also quotes.
void desktop_address(struct buf *out, struct text path);

// Adds one of the settings of GNOME, which other desktops have too. False when there is none.
bool desktop_setting(struct buf *out, const char *key);

// Adds the name of the computer.
bool desktop_computer(struct buf *out);

// Finds the font that is used for `pattern`. Adds its file, with a 0 behind it, and gives the number of the font in
// that. `families` are the ones to take, with commas between them, as there is always an answer; "" takes any.
bool desktop_font(struct buf *file, const char *pattern, const char *families, unsigned *number);
