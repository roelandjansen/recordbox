#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Choosing files and folders, in the window that the desktop has for it: that of its portal, or else zenity. The app
// goes on meanwhile. There is one at a time.
//

enum choose_kind {
	CHOOSE_FILE,
	CHOOSE_FILES,
	CHOOSE_FOLDER,
	CHOOSE_SAVE,
};

struct choose_filter {
	const char *name;
	const char *endings;		// "mp3;m4a"
};

struct choose_options {
	uint32_t kind;
	const char *title;
	const char *folder;		// where it starts; empty: the desktop decides
	const char *name;		// for a file to save; may be empty
	const struct choose_filter *filters;
	size_t filter_count;
};

enum choose_state {
	CHOOSE_NONE,			// nothing was asked
	CHOOSE_WAITS,
	CHOOSE_CANCELLED,
	CHOOSE_DONE,
	CHOOSE_FAILED,			// there is no window for it
};

// False when one is open already, or without memory. What is in `options` is copied. For the main thread.
bool choose_start(const struct choose_options *options);

// Whether choose_result has an end to tell.
bool choose_ready(void);

// How it went. An end is told once. `text` is then the paths, each with a 0 behind it, or why it failed, and is for
// choose_free. In all other cases it is NULL.
enum choose_state choose_result(char **text, size_t *len);
void choose_free(char *text);
