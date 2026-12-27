#pragma once

#include "text.h"

//
// The texts of Preferences, laid out as JUCE does for rekordbox: the height of a font is from ascent to descent, and lines
// are that height apart.
//

enum label_place {
	LABEL_TOP_LEFT,
	LABEL_LEFT,			// from here on in the middle of the height
	LABEL_CENTER,
	LABEL_RIGHT,
	LABEL_TOP_RIGHT,
};

struct label_style {
	int family;			// see text.h
	float height;
	bool bold;			// what `family` is; it is not made bold here
	struct color color;
};

struct point label_extent(struct text *t, float scale, const struct label_style *style, const char *s, size_t length);

// With its left top at `at`.
void label_draw_at(struct text *t, const struct paint *p, const struct label_style *style, struct point at, const char *s, size_t length);

// In a box, which it may be larger than. Returns where the text is.
struct rect label_draw(struct text *t, const struct paint *p, const struct label_style *style, struct rect box, enum label_place place,
	const char *s, size_t length);
