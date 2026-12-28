#pragma once

#include "controls.h"
#include "text.h"

//
// Buttons with a text, and small boxes to tick beside one. The sizes and places are those of egui 0.31, see
// app/THIRD-PARTY-NOTICES.md. The face of a button is drawn with control_face.
//

struct caption {
	const char *s;			// UTF-8
	size_t length;
	int family;			// of fonts
	float size;			// of the letters
	struct color color;
	float raised;			// as in a text_style
};

struct button {
	struct caption caption;
	struct point pad;		// around the caption
	struct point least;		// size, with what is around
	struct point align;		// of the caption in the button: 0 left or top, 0.5 in the middle, 1 right or bottom
};

// `room` is how wide it may be: a longer caption is broken into lines. 0: any width.
struct point button_size(struct text *t, float scale, const struct button *b, float room);

// The caption, which shows the picture of the letters, so not with other things in one mesh. Returns where it is.
struct rect button_caption(struct text *t, const struct paint *p, const struct button *b, struct rect r, float room);

//
// To tick
//

enum tick_state {
	TICK_OFF,
	TICK_ON,
	TICK_PARTLY,			// on for some of the things it is about
};

struct tick {
	struct caption caption;		// can be empty: only the box
	uint32_t state;			// enum tick_state
	bool round;			// one of several, of which one is on
	float box;			// width of the box
	float mark;			// width of the mark in it
	float gap;			// between box and caption
	struct point least;
};

struct mark {
	float width;			// of its lines
	struct color color;
};

// As struct faces: at rest, under the mouse, and pressed.
struct marks {
	struct mark rest;
	struct mark over;
	struct mark down;
};

struct point tick_size(struct text *t, float scale, const struct tick *k, float room);
void tick_face(const struct paint *p, const struct tick *k, struct rect r, const struct faces *f, const struct marks *m);
struct rect tick_caption(struct text *t, const struct paint *p, const struct tick *k, struct rect r, float room);
