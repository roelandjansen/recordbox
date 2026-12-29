#pragma once

#include "panel.h"

//
// What the panels of the players have in common: colours and buttons.
//

struct player_view {
	struct panel *p;
	struct rect r;			// of the panel
	bool tips;
	uint32_t clicked;		// the control that was
};

struct rect player_around(struct point at, float w, float h);
struct point player_middle(struct rect r);

//
// Drawing
//

struct color player_gray(const struct player_view *v, uint32_t rgb);
struct color player_color(const struct player_view *v, enum theme_color c);

// As something shows under the mouse.
struct color player_lighter(struct color c);

void player_fill(const struct player_view *v, struct rect r, float radius, struct color c);

void player_write(const struct player_view *v, struct point at, enum panel_font font, float size, struct color c, const char *s, size_t length);

// In capitals. `align`: 0.5, or 0 for one that begins at `at`.
void player_caption(const struct player_view *v, struct point at, float align, struct color c, const char *s);

//
// Controls
//

void player_tip(const struct player_view *v, uint32_t id, const char *s);

struct panel_use player_react(struct player_view *v, uint32_t id, struct rect r);

// The face of a button that has this colour at rest.
void player_face(const struct player_view *v, struct rect r, float radius, const struct panel_use *a, struct color rest, struct color down);

// Without its text.
void player_button(struct player_view *v, uint32_t id, struct rect r, struct color rest);

// One with a sign, which is drawn with what this returns.
struct paint player_sign(struct player_view *v, uint32_t id, struct rect r, struct color rest, const char *what);

// It stays on: blue, or only an edge.
void player_toggle(struct player_view *v, uint32_t id, struct rect r, bool on, const char *label, const char *what);

// Blue while it is lit; otherwise it is as a button.
void player_lamp(struct player_view *v, uint32_t id, struct rect r, bool lit, const char *label, const char *what);

//
// The round buttons. They are `size` across. `hover` and `press` as in struct panel_use.
//

// `lit`: its ring. `loaded`: it does something.
void player_cue(const struct player_view *v, struct point at, float size, bool lit, bool loaded, float hover, float press);

void player_play(const struct player_view *v, struct point at, float size, bool playing, float hover, float press);

//
// What is known of a track
//

// For how a time is written; a time before the start is 0.
long long player_tenths(double seconds);

// Minutes and seconds after `sign`, from the middle of its left. The tenths are smaller, on the same line.
void player_time(const struct player_view *v, struct point at, const char *sign, double seconds, struct color c);

// The same, all of it in one size; `align` as for panel_write.
void player_time_plain(const struct player_view *v, const struct panel_text *style, struct point at, struct point align, const char *sign, double seconds);

// In one line from `at`, which is the middle of its left, to `right`. One that is too long is whole in its tip.
void player_long(const struct player_view *v, uint32_t id, const struct panel_text *style, struct point at, float right, const char *s, size_t length);

struct player_photo {
	uint32_t picture;		// 0: none
	struct point size;
	struct color tint;
};

// It keeps its shape. A click is for unloading the track; without one it is a disc and no control.
void player_artwork(struct player_view *v, uint32_t id, struct rect r, bool loaded, const struct player_photo *photo);

//
// Zoom, over the left of the enlarged waveform
//

// Three controls, from `first` on: in, back, out. `back` is what is behind them, 76 high, and `x` the middle of the buttons.
void player_zoom(struct player_view *v, uint32_t first, struct rect back, float x);

//
// Knobs
//

// 20 across; it is dragged up and down, all of its way in 150 points. The value is from 0 to 1, and `rest` after a double
// click. `fill`: of its ring up to the pointer; COLOR_NONE: as the rest. Returns whether the user changed it.
bool player_knob(struct player_view *v, uint32_t id, struct point at, float rest, struct color fill, struct color pointer, float *value);

//
// The separated parts of a track
//

enum stem {
	STEM_VOCAL,
	STEM_INST,
	STEM_BASS,
	STEM_DRUMS,
	STEM_COUNT
};

const char *player_stem_name(uint32_t stem);
struct color player_stem_color(uint32_t stem);

// A button for one, in its colour while it sounds. `size` is that of its letters.
void player_stem(struct player_view *v, uint32_t id, struct rect r, uint32_t stem, bool sounds, float size);
