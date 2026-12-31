#pragma once

#include "panel.h"

//
// What only some pages of Preferences have.
//

// To be turned, 60 x 50 from `at`: `value` goes from 0 to 1.
void prefs_knob(const struct paint *p, struct point at, float value, bool light, bool enabled);

// How a fader of a channel works: slow first, straight, or fast first. 24 x 15, from its left bottom.
void prefs_curve(const struct paint *p, struct point at, uint32_t kind, struct color color);

// How the crossfader works: softly, or `sharp`. 20 x 11, from its left top.
void prefs_crossfade(const struct paint *p, struct point at, bool sharp, struct color color);

// Where the signal of a turntable would show, 294 x 222.
void prefs_signal(const struct paint *p, struct point at, bool light);

// A turntable, 150 x 133, and a channel of the mixer, 18 across around `at`.
void prefs_turntable(const struct paint *p, struct point at, bool light);
void prefs_channel(const struct paint *p, struct point at, bool light);

// The picture on a jog wheel, 100 x 100.
void prefs_jog(const struct paint *p, struct point at, bool light);

// A field with a colour that a click changes.
void prefs_color(const struct paint *p, struct rect r, struct color color, bool light);

//
// Two lists of names, of which one shows on players: categories, or ways to sort
//

#define PREFS_ORDER_WIDTH 628.0f
#define PREFS_ORDER_HEIGHT 484.0f

struct prefs_order {
	const char *heads[2];		// over what does not show, and what does
	bool can_add;
	bool can_remove;
	bool can_go_down;
	bool can_go_up;
};

enum prefs_order_done {
	PREFS_ORDER_NOTHING,
	PREFS_ORDER_ADD,
	PREFS_ORDER_REMOVE,
	PREFS_ORDER_DOWN,
	PREFS_ORDER_UP,
};

// Where the program puts the names of the one or the other list.
struct rect prefs_order_list(struct rect r, uint32_t list);

enum prefs_order_done prefs_order_show(struct panel *p, struct rect r, const struct prefs_order *o);

struct prefs_name {
	const char *name;
	size_t length;
	bool chosen;
	bool fixed;			// it always shows
};

#define PREFS_NAME_HEIGHT 20.0f

// Returns the one that was clicked, from 1, or 0.
uint32_t prefs_names_show(struct panel *p, struct rect r, const struct prefs_name *names, uint32_t count);

//
// The commands with their keys
//

struct prefs_key {
	uint32_t id;			// each has its own
	const char *name;
	size_t name_length;
	const char *key;		// NULL: the head of some commands, which opens and closes them
	size_t key_length;
	const char *tip;
	size_t tip_length;
	bool open;			// a head whose commands show
	bool works;
	bool waits;			// for its new key
};

#define PREFS_KEY_HEIGHT 24.0f

// `fixed`: the keys cannot be changed. Returns the one that was clicked, from 1, or 0.
uint32_t prefs_keys_show(struct panel *p, struct rect r, const struct prefs_key *keys, uint32_t count, bool fixed);

//
// How loud something has to be to be recorded, with what comes in now below it
//

#define PREFS_SILENCE_HEIGHT 81.0f

struct prefs_silence {
	float value;			// dB, from -78 to -6
	float levels[2];		// of the left and the right, dB
	float peaks[2];			// that they had a moment ago
};

// Returns the value, which a double click or a click with a key held sets back.
float prefs_silence_show(struct panel *p, struct rect r, const struct prefs_silence *s);
