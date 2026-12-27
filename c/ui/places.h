#pragma once

#include <stdbool.h>
#include <stddef.h>

//
// Where the windows were and how large, kept in a small text file. One line per window:
//
//	main 120 80 1512 943 normal
//
// The first two numbers are "-" when the desktop does not tell a program where its windows are.
//

#define PLACES_MAX 8
#define PLACES_NAME 16

struct place {
	char name[PLACES_NAME];		// letters
	bool positioned;		// x and y are known
	int x;
	int y;
	int w;
	int h;
	bool maximized;			// the rest is then the size and place to go back to
};

struct places {
	struct place list[PLACES_MAX];
	size_t count;
};

struct screen {
	int x;
	int y;
	int w;
	int h;
};

// Lines that are not as they should be are left out. False when there is no file to read.
bool places_load(struct places *p, const char *path);

// Writes a new file and puts it in the place of the old one.
bool places_save(const struct places *p, const char *path);

const struct place *places_find(const struct places *p, const char *name);

// Adds a place or replaces the one of that name.
void places_set(struct places *p, const struct place *place);

bool places_same(const struct place *a, const struct place *b);

// Enough of the top of the window is on a screen to take hold of it.
bool places_reachable(const struct place *p, const struct screen *screens, size_t count);
