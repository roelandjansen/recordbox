#pragma once

#include "paint.h"

//
// Lines of text as triangles. The pictures of the letters are drawn once, together in one picture, which the triangles
// then show parts of. The looks are egui's: letters start at whole pixels and are not fitted to them.
//

#define TEXT_PICTURE 2048		// pixels, both ways
#define TEXT_FALLBACKS 8

struct text;

// A font file, see font.h for `data`.
struct text_face {
	const uint8_t *data;
	int index;
	float scale;			// how large to draw it, for one that looks too large beside others; normally 1
	uint32_t skip_from;		// letters that it has, but wrong; 0 and 0: none
	uint32_t skip_to;
};

struct text_style {
	int family;
	float size;			// points for an em
	float line;			// from one line to the next; 0: as the font says
	float spacing;			// more room between letters
	float wrap;			// longer lines are broken, at a space if there is one; to whole points; 0: never
	struct color color;
	float raised;			// where letters are in a row that is rounded to more or fewer pixels: 0: at its bottom, 1: at its top
	float align;			// of each line: 0: it starts at the place of the text, 0.5: its middle is there, 1: its end
};

// The picture of the letters, and what changed in it since text_shown.
struct text_picture {
	const struct color *pixels;	// white, TEXT_PICTURE in each row
	int x;
	int y;
	int width;			// 0: nothing
	int height;
	bool restarted;			// it was full: what was made before shows wrong letters, and has to be made again
};

// NULL: there was no memory.
struct text *text_new(void);
void text_free(struct text *t);

// The number of a family of fonts: a letter that the first one does not have comes from the next one that has it. Below 0:
// none of them can be read. One that cannot be read is left out.
int text_add_family(struct text *t, const struct text_face *faces, size_t count);

// Called before the first text of each frame. A picture that is nearly full starts again here, where nothing shows it yet.
void text_begin(struct text *t);

// The size in points from which a font is `height` points high, from ascent to descent.
float text_size_for(const struct text *t, int family, float height);

// The width of the longest line, and the height of all; for a screen of `scale` pixels per point.
struct point text_extent(struct text *t, float scale, const struct text_style *style, const char *s, size_t length);

// Where a letter is in its line.
struct text_column {
	float x;
	float width;
};

// The size of one line without '\n', and the places of its letters: one for each code point, so at most `length`.
struct point text_columns(struct text *t, float scale, const struct text_style *style, const char *s, size_t length, struct text_column *columns);

// `at` is the left top. The triangles show the picture, not a color only.
void text_draw(struct text *t, const struct paint *p, const struct text_style *style, struct point at, const char *s, size_t length);

struct text_picture text_picture(const struct text *t);
void text_shown(struct text *t);

// The height of a line as the font has it, which text_extent rounds to whole pixels.
float text_line_height(const struct text *t, float scale, const struct text_style *style);

//
// A text that is cut to the room for it, with "…" in place of the rest
//

enum text_keep {
	TEXT_KEEP_START,
	TEXT_KEEP_END,			// for paths: the folder itself is at the end
};

// The bytes that stay; the rest is what "…" stands for. All of it, and not cut: it fits. Only one line stays.
struct text_part {
	size_t from;
	size_t to;
	bool cut;
};

struct text_part text_fit(struct text *t, float scale, const struct text_style *style, const char *s, size_t length, float room,
	enum text_keep keep);
