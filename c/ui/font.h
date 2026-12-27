#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// A font file: sizes, and pictures of its letters. Only for the fonts of the app and of the system:
// stb_truetype, which reads them, does not check whether the file makes sense.
//

struct font;

// How a letter lies around the point where it is written, in whole pixels; y goes down.
struct font_box {
	int x;
	int y;
	int width;			// 0: nothing to draw, such as a space
	int height;
};

// `data` has to stay. `index` is the number of the font in the file. NULL: this is not a font.
struct font *font_open(const uint8_t *data, int index);
void font_close(struct font *f);

//
// Sizes, in units of the font
//

float font_em(const struct font *f);
float font_ascent(const struct font *f);	// above the line
float font_descent(const struct font *f);	// below it, so below 0
float font_line_gap(const struct font *f);
float font_height(const struct font *f);	// from ascent to descent

//
// Letters. 0 is the glyph for one that the font does not have.
//

int font_glyph(const struct font *f, uint32_t letter);
float font_advance(const struct font *f, int glyph);
float font_kerning(const struct font *f, int before, int glyph);

// `scale` is pixels per unit.
struct font_box font_glyph_box(const struct font *f, int glyph, float scale);

// How much of each pixel of the box is covered, 0 to 1, row by row. False: the letter has no outline.
bool font_draw_glyph(const struct font *f, int glyph, float scale, struct font_box box, float *cover);
