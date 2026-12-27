#include "text.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "font.h"

#define FACES 64
#define FAMILIES 32

struct face {
	struct font *font;
	struct text_face how;
};

struct family {
	int faces[TEXT_FALLBACKS];
	int count;
};

// A letter of a face at a size.
struct letter {
	uint32_t code;
	uint32_t pixels;		// from ascent to descent; 0: this place in the table is free
	int face;
	int glyph;			// 0: the face does not have it
	float advance;			// in pixels
	struct font_box box;
	int u;				// where in the picture
	int v;
};

struct text {
	struct face faces[FACES];
	int face_count;
	struct family families[FAMILIES];
	int family_count;
	struct letter *letters;		// a table by hash
	size_t letter_count;
	size_t letter_room;		// a power of two
	struct color *pixels;
	int row_x;			// where the next letter goes
	int row_y;
	int row_height;
	int x0;				// what changed
	int y0;
	int x1;
	int y1;
	bool restarted;
};

// A face at a size, in points.
struct sized {
	int face;
	uint32_t pixels;
	float ascent;
	float height;
	float shift;			// down, for one that is drawn smaller
};

struct line {
	float x;
	int before;			// the glyph before, 0: none
	int before_face;
};

struct text *text_new(void)
{
	struct text *t = calloc(1, sizeof(*t));

	if (!t)
		return NULL;
	t->pixels = calloc(TEXT_PICTURE * TEXT_PICTURE, sizeof(*t->pixels));
	t->letters = calloc(1024, sizeof(*t->letters));
	t->letter_room = 1024;
	if (!t->pixels || !t->letters) {
		text_free(t);
		return NULL;
	}
	return t;
}

void text_free(struct text *t)
{
	if (!t)
		return;
	for (int i = 0; i < t->face_count; i++)
		font_close(t->faces[i].font);
	free(t->letters);
	free(t->pixels);
	free(t);
}

// The number of the face, opened now or before. Below 0: it cannot be read.
static int add_face(struct text *t, const struct text_face *how)
{
	struct font *font;

	for (int i = 0; i < t->face_count; i++) {
		if (t->faces[i].how.data == how->data && t->faces[i].how.index == how->index)
			return i;
	}
	if (t->face_count == FACES || !how->data)
		return -1;
	font = font_open(how->data, how->index);
	if (!font)
		return -1;
	t->faces[t->face_count] = (struct face){ font, *how };
	return t->face_count++;
}

int text_add_family(struct text *t, const struct text_face *faces, size_t count)
{
	struct family f = { .count = 0 };

	for (size_t i = 0; i < count && f.count < TEXT_FALLBACKS; i++) {
		const int face = add_face(t, &faces[i]);

		if (face >= 0)
			f.faces[f.count++] = face;
	}
	if (f.count == 0 || t->family_count == FAMILIES)
		return -1;
	t->families[t->family_count] = f;
	return t->family_count++;
}

static bool known(const struct text *t, int family)
{
	return family >= 0 && family < t->family_count;
}

float text_size_for(const struct text *t, int family, float height)
{
	const struct font *f;

	if (!known(t, family))
		return height;
	f = t->faces[t->families[family].faces[0]].font;
	return height * (font_em(f) / font_height(f));
}

//
// The picture
//

static void restart(struct text *t)
{
	memset(t->pixels, 0, TEXT_PICTURE * TEXT_PICTURE * sizeof(*t->pixels));
	memset(t->letters, 0, t->letter_room * sizeof(*t->letters));
	t->letter_count = 0;
	t->row_x = 0;
	t->row_y = 0;
	t->row_height = 0;
	t->x0 = 0;
	t->y0 = 0;
	t->x1 = TEXT_PICTURE;
	t->y1 = TEXT_PICTURE;
	t->restarted = true;
}

// Finds room, with an empty pixel to the next letters. False: the picture is full.
static bool find_room(struct text *t, int width, int height, int *x, int *y)
{
	if (t->row_x + width > TEXT_PICTURE) {
		t->row_x = 0;
		t->row_y += t->row_height + 1;
		t->row_height = 0;
	}
	if (t->row_y + height > TEXT_PICTURE)
		return false;
	*x = t->row_x;
	*y = t->row_y;
	t->row_x += width + 1;
	if (height > t->row_height)
		t->row_height = height;
	return true;
}

static void draw_letter(struct text *t, struct letter *l, float scale)
{
	const struct font_box box = l->box;
	float *cover;

	// One this large would leave no room for others.
	if (box.width <= 0 || box.height <= 0 || box.width > TEXT_PICTURE / 2 || box.height > TEXT_PICTURE / 2) {
		l->box.width = 0;
		return;
	}
	cover = malloc((size_t)box.width * (size_t)box.height * sizeof(*cover));
	if (!cover || !font_draw_glyph(t->faces[l->face].font, l->glyph, scale, box, cover)) {
		free(cover);
		l->box.width = 0;
		return;
	}
	if (!find_room(t, box.width, box.height, &l->u, &l->v)) {
		restart(t);
		find_room(t, box.width, box.height, &l->u, &l->v);
	}
	for (int y = 0; y < box.height; y++) {
		struct color *row = t->pixels + (l->v + y) * TEXT_PICTURE + l->u;

		for (int x = 0; x < box.width; x++) {
			// egui makes thin parts stronger in the same way.
			const uint8_t a = (uint8_t)(powf(cover[y * box.width + x], 0.55f) * 255.0f + 0.5f);

			row[x] = (struct color){ a, a, a, a };
		}
	}
	free(cover);
	if (t->x0 == t->x1) {
		t->x0 = TEXT_PICTURE;
		t->y0 = TEXT_PICTURE;
	}
	t->x0 = l->u < t->x0 ? l->u : t->x0;
	t->y0 = l->v < t->y0 ? l->v : t->y0;
	t->x1 = l->u + box.width > t->x1 ? l->u + box.width : t->x1;
	t->y1 = l->v + box.height > t->y1 ? l->v + box.height : t->y1;
}

struct text_picture text_picture(const struct text *t)
{
	return (struct text_picture){ t->pixels, t->x0, t->y0, t->x1 - t->x0, t->y1 - t->y0, t->restarted };
}

void text_shown(struct text *t)
{
	t->x0 = 0;
	t->y0 = 0;
	t->x1 = 0;
	t->y1 = 0;
	t->restarted = false;
}

//
// Letters
//

// Where the letter is in the table, or the free place for it.
static struct letter *place(struct letter *table, size_t room, uint32_t code, int face, uint32_t pixels)
{
	size_t i = (code * 0x9e3779b1u ^ (uint32_t)face * 0x85ebca6bu ^ pixels * 0xc2b2ae35u) & (room - 1);

	while (table[i].pixels && (table[i].code != code || table[i].face != face || table[i].pixels != pixels))
		i = (i + 1) & (room - 1);
	return &table[i];
}

static void grow(struct text *t)
{
	const size_t room = 2 * t->letter_room;
	struct letter *more = calloc(room, sizeof(*more));

	if (!more) {
		restart(t);
		return;
	}
	for (size_t i = 0; i < t->letter_room; i++) {
		const struct letter *l = &t->letters[i];

		if (l->pixels)
			*place(more, room, l->code, l->face, l->pixels) = *l;
	}
	free(t->letters);
	t->letters = more;
	t->letter_room = room;
}

static struct letter find(struct text *t, int face, uint32_t pixels, uint32_t code)
{
	const struct face *f = &t->faces[face];
	struct letter l = *place(t->letters, t->letter_room, code, face, pixels);
	const float scale = (float)pixels / font_height(f->font);
	const bool skipped = f->how.skip_from <= code && code <= f->how.skip_to && f->how.skip_to > 0;

	if (l.pixels)
		return l;
	l = (struct letter){ .code = code, .pixels = pixels, .face = face, .glyph = skipped ? 0 : font_glyph(f->font, code) };
	if (l.glyph != 0) {
		l.advance = scale * font_advance(f->font, l.glyph);
		l.box = font_glyph_box(f->font, l.glyph, scale);
		draw_letter(t, &l, scale);
	}
	if (4 * (t->letter_count + 1) > 3 * t->letter_room)
		grow(t);
	*place(t->letters, t->letter_room, code, face, pixels) = l;
	t->letter_count++;
	return l;
}

static float to_32nd(float v)
{
	return roundf(v * 32.0f) / 32.0f;
}

static struct sized size_of(const struct text *t, int face, float scale, float size)
{
	const struct face *f = &t->faces[face];
	const float pixels = scale * size * (font_height(f->font) / font_em(f->font));
	const float unit = pixels / font_height(f->font);
	const float ascent = to_32nd(unit * font_ascent(f->font) / scale);
	const float descent = to_32nd(unit * font_descent(f->font) / scale);
	const float drawn = roundf(pixels * f->how.scale);

	return (struct sized){
		.face = face,
		.pixels = drawn < 1 ? 1 : drawn > 4096 ? 4096 : (uint32_t)drawn,
		.ascent = ascent,
		.height = ascent - descent + to_32nd(unit * font_line_gap(f->font) / scale),
		.shift = roundf(-(1.0f - f->how.scale) * 0.5f * (ascent + descent) * scale) / scale,
	};
}

// Marks for joining letters and for the direction, which have no looks.
static bool invisible(uint32_t code)
{
	return code == '\r' || (code >= 0x200b && code <= 0x200f) || (code >= 0x202a && code <= 0x202e) ||
		(code >= 0x2060 && code <= 0x2064) || (code >= 0x2066 && code <= 0x206f) || code == 0xfeff;
}

// The letter from the first face that has it, else a square, else a question mark. False: none of them is there.
static bool find_in_family(struct text *t, const struct family *f, const struct sized *sizes, uint32_t code, struct letter *l, int *which)
{
	const uint32_t tries[] = { code, 0x25fb, '?' };

	for (size_t i = 0; i < 3; i++) {
		for (int j = 0; j < f->count; j++) {
			*l = find(t, sizes[j].face, sizes[j].pixels, tries[i]);
			*which = j;
			if (l->glyph != 0)
				return true;
		}
	}
	return false;
}

// The next letter of UTF-8. A broken one gives U+FFFD.
static uint32_t next_code(const char *s, size_t length, size_t *at)
{
	const uint8_t first = (uint8_t)s[(*at)++];
	const int more = first < 0x80 ? 0 : first >= 0xf0 && first < 0xf8 ? 3 : first >= 0xe0 && first < 0xf0 ? 2 : first >= 0xc0 && first < 0xe0 ? 1 : -1;
	uint32_t code = more == 0 ? first : first & (0x3fu >> (more < 0 ? 0 : more));

	if (more < 0)
		return 0xfffd;
	for (int i = 0; i < more; i++) {
		if (*at >= length || ((uint8_t)s[*at] & 0xc0) != 0x80)
			return 0xfffd;
		code = code << 6 | ((uint8_t)s[(*at)++] & 0x3f);
	}
	return code;
}

static float to_pixel(float v, float scale)
{
	return roundf(v * scale) / scale;
}

static void quad(struct mesh *m, float x, float y, float w, float h, const struct letter *l, struct color c)
{
	const float u0 = (float)l->u / TEXT_PICTURE;
	const float v0 = (float)l->v / TEXT_PICTURE;
	const float u1 = (float)(l->u + l->box.width) / TEXT_PICTURE;
	const float v1 = (float)(l->v + l->box.height) / TEXT_PICTURE;
	const uint32_t first = mesh_picture_vertex(m, x, y, u0, v0, c);

	mesh_picture_vertex(m, x + w, y, u1, v0, c);
	mesh_picture_vertex(m, x, y + h, u0, v1, c);
	mesh_picture_vertex(m, x + w, y + h, u1, v1, c);
	mesh_triangle(m, first, first + 1, first + 2);
	mesh_triangle(m, first + 2, first + 1, first + 3);
}

// Goes through the text, and draws it when there is a mesh. Returns its size.
static struct point run(struct text *t, struct mesh *m, float scale, const struct text_style *style, struct point at, const char *s, size_t length)
{
	struct sized sizes[TEXT_FALLBACKS] = { { 0 } };
	const struct family *f;
	struct line line = { 0 };
	float width = 0;
	float y = 0;
	float height;
	float row;

	if (!known(t, style->family) || !(scale > 0) || !(style->size > 0))
		return (struct point){ 0, 0 };
	f = &t->families[style->family];
	for (int i = 0; i < f->count; i++)
		sizes[i] = size_of(t, f->faces[i], scale, style->size);
	height = style->line > 0 ? style->line : sizes[0].height;
	row = to_pixel(height, scale);
	at = (struct point){ to_pixel(at.x, scale), to_pixel(at.y, scale) };

	for (size_t i = 0; i < length;) {
		const uint32_t code = next_code(s, length, &i);
		struct letter l;
		int which;
		float advance;

		if (code == '\n') {
			line = (struct line){ 0 };
			y = to_pixel(y + row, scale);
			continue;
		}
		if (invisible(code))
			continue;
		if (!find_in_family(t, f, sizes, code == '\t' || code == 0x2009 ? ' ' : code, &l, &which))
			continue;
		if (line.before) {
			const struct font *font = t->faces[l.face].font;

			if (line.before_face == l.face)
				line.x += (float)l.pixels / font_height(font) * font_kerning(font, line.before, l.glyph) / scale;
			line.x += style->spacing;
		}
		advance = l.advance / scale;
		if (code == '\t')
			advance *= 4;
		else if (code == 0x2009)
			advance = fminf(sizes[which].height / 6.0f, advance * 0.5f);
		if (m && l.box.width > 0) {
			const float base = to_pixel(y + sizes[which].ascent + (row - height) + 0.5f * (sizes[0].height - sizes[which].height), scale);
			const float left = to_pixel(line.x + (float)l.box.x / scale, scale);
			const float top = to_pixel(base + ((float)l.box.y / scale + sizes[which].shift), scale);

			quad(m, at.x + left, at.y + top, (float)l.box.width / scale, (float)l.box.height / scale, &l, style->color);
		}
		width = fmaxf(width, line.x + advance);
		line = (struct line){ to_pixel(line.x + advance, scale), l.glyph, l.face };
	}
	return (struct point){ to_32nd(width), to_32nd(to_pixel(y + row, scale)) };
}

struct point text_extent(struct text *t, float scale, const struct text_style *style, const char *s, size_t length)
{
	return run(t, NULL, scale, style, (struct point){ 0, 0 }, s, length);
}

void text_draw(struct text *t, const struct paint *p, const struct text_style *style, struct point at, const char *s, size_t length)
{
	run(t, p->mesh, p->scale, style, at, s, length);
}
