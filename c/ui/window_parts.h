#pragma once

#include <SDL3/SDL.h>

#include "places.h"
#include "window.h"

//
// What window.c, input.c and draw.c share.
//

#define WINDOWS_MAX 4

struct win {
	SDL_Window *window;
	SDL_Renderer *renderer;
	int slot;			// in win_all, and for its textures
	bool typing;
	bool drawable;

	//
	// Its place, see track() in window.c
	//
	bool keep;
	bool hold;
	struct place kept;
	struct place seen;
	uint64_t seen_at;		// 0: nothing seen yet
};

extern struct win *win_all[WINDOWS_MAX];
extern uint32_t win_wake_event;

struct win *win_by_id(SDL_WindowID id);

// Follows the places of the windows. True while one has just moved, and this must be called again soon.
bool win_track(void);

// Pixels per unit that SDL gives sizes and mouse places in.
float win_density(struct win *w);

// The textures of a window that goes, or all of them after the graphics card lost them.
void draw_forget(struct win *w);
void draw_stop(void);

// The names that egui has for a key; empty if none. `room` holds a character of UTF-8.
const char *key_physical(SDL_Scancode code);
const char *key_logical(SDL_Scancode code, SDL_Keymod mod, char room[8]);
