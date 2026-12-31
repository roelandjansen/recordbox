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
	bool drawn;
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
	struct placed *line;		// the letters of a line, while it is made
	int line_room;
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
	free(t->line);
	free(t);
}

// The number of the face, opened now or before. Below 0: it cannot be read.
static int add_face(struct text *t, const struct text_face *how)
{
	struct font *font;

	for (int i = 0; i < t->face_count; i++) {
		const struct text_face *f = &t->faces[i].how;

		if (f->data == how->data && f->index == how->index && f->scale == how->scale && f->skip_from == how->skip_from && f->skip_to == how->skip_to)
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

void text_begin(struct text *t)
{
	if (4 * t->row_y > 3 * TEXT_PICTURE) {
		restart(t);
		t->restarted = false;
	}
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

static void keep(struct text *t, const struct letter *l)
{
	struct letter *to = place(t->letters, t->letter_room, l->code, l->face, l->pixels);

	if (!to->pixels) {
		if (4 * (t->letter_count + 1) > 3 * t->letter_room) {
			grow(t);
			to = place(t->letters, t->letter_room, l->code, l->face, l->pixels);
		}
		t->letter_count++;
	}
	*to = *l;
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
	}
	keep(t, &l);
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

// The same letter, now that it has to be in the picture.
static struct letter drawn(struct text *t, struct letter l)
{
	const uint32_t code = l.code;

	if (l.drawn || l.box.width <= 0)
		return l;
	l = find(t, l.face, l.pixels, code);
	if (!l.drawn) {
		draw_letter(t, &l, (float)l.pixels / font_height(t->faces[l.face].font));
		l.drawn = true;
		keep(t, &l);
	}
	return l;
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

//
// Lines
//

// One letter of a line that is being made.
struct placed {
	struct letter letter;
	uint32_t code;			// the letter may be a sign for one that no font has
	int which;			// the font of the family
	float x;
	float advance;
};

// The best places so far to go on with a next line; -1: none. The line ends with this letter.
struct breaks {
	int space;
	int ideograph;			// Chinese and Japanese can be broken nearly everywhere
	int before_ideograph;
	int dash;
	int mark;
	int any;
};

static bool is_space(uint32_t c)
{
	return (c >= '\t' && c <= '\r') || c == ' ' || c == 0x85 || c == 0x1680 || (c >= 0x2000 && c <= 0x200a) || c == 0x2028 || c == 0x2029 ||
		c == 0x202f || c == 0x205f || c == 0x3000;
}

static bool is_ideograph(uint32_t c)
{
	return (c >= 0x4e00 && c <= 0x9fff) || (c >= 0x3400 && c <= 0x4dbf) || (c >= 0x2b740 && c <= 0x2b81f) || (c >= 0x3040 && c <= 0x30ff);
}

// Those that a line of Japanese does not start with.
static bool starts_no_line(uint32_t c)
{
	static const uint16_t list[] = {
		'!', '"', '\'', ')', ',', '.', ':', ';', '?', ']', 0x00bb, 0x2010, 0x2013, 0x203c, 0x2047, 0x2048, 0x2049, 0x3001, 0x3002, 0x3005,
		0x3009, 0x300b, 0x300d, 0x300f, 0x3011, 0x3015, 0x3017, 0x3019, 0x301c, 0x301f, 0x303b, 0x3041, 0x3043, 0x3045, 0x3047, 0x3049, 0x3063,
		0x3083, 0x3085, 0x3087, 0x308e, 0x3095, 0x3096, 0x30a0, 0x30a1, 0x30a3, 0x30a5, 0x30a7, 0x30a9, 0x30c3, 0x30e3, 0x30e5, 0x30e7, 0x30ee,
		0x30f5, 0x30f6, 0x30fb, 0x30fc, 0x30fd, 0x30fe, 0xff5d, 0xff60,
	};

	for (size_t i = 0; i < sizeof(list) / sizeof(list[0]); i++) {
		if (list[i] == c)
			return true;
	}
	return c >= 0x31f0 && c <= 0x31ff;
}

static void note_break(struct breaks *b, int i, uint32_t c, uint32_t next)
{
	const bool punctuation = (c >= '!' && c <= '/') || (c >= ':' && c <= '@') || (c >= '[' && c <= '`') || (c >= '{' && c <= '~');

	if (is_space(c))
		b->space = i;
	else if (is_ideograph(c) && !starts_no_line(next))
		b->ideograph = i;
	else if (c == '-')
		b->dash = i;
	else if (punctuation)
		b->mark = i;
	else if (is_ideograph(next))
		b->before_ideograph = i;
	b->any = i;
}

static int best_break(const struct breaks *b, int start)
{
	int word = b->space > b->ideograph ? b->space : b->ideograph;

	word = b->before_ideograph > word ? b->before_ideograph : word;
	if (word >= start)
		return word;
	if (b->dash >= start)
		return b->dash;
	return b->mark >= start ? b->mark : b->any >= start ? b->any : -1;
}

// What is the same for all lines of a text.
struct layout {
	struct mesh *mesh;		// NULL: only the size is wanted
	float scale;
	const struct text_style *style;
	struct sized sizes[TEXT_FALLBACKS];
	struct point at;
	float height;			// of a line
	float row;			// the same in whole pixels
	float y;
	float width;
};

// How far a line is moved to the left; the spaces around it do not count when it is not at the left. Its width goes to `width`.
static float line_start(const struct layout *l, const struct placed *letters, int count, float *width)
{
	int first = 0;
	int last = count - 1;

	if (count == 0) {
		*width = 0;
		return 0;
	}
	if (l->style->align > 0) {
		while (first < last && is_space(letters[first].code))
			first++;
		if (is_space(letters[first].code))
			first = 0;	// nothing but spaces
		else
			while (is_space(letters[last].code))
				last--;
	}
	*width = letters[last].x + letters[last].advance - letters[first].x;
	return letters[first].x + l->style->align * *width;
}

static void draw_line(struct text *t, struct layout *l, const struct placed *letters, int count)
{
	float width;
	const float start = line_start(l, letters, count, &width);

	for (int i = 0; l->mesh && i < count; i++) {
		const struct placed *p = &letters[i];
		const struct sized *size = &l->sizes[p->which];
		const struct letter letter = drawn(t, p->letter);

		if (letter.box.width > 0) {
			const float base = to_pixel(l->y + size->ascent + (1 - l->style->raised) * (l->row - l->height) + 0.5f * (l->sizes[0].height - size->height), l->scale);
			const float left = to_pixel(p->x - start, l->scale) + (float)letter.box.x / l->scale;
			const float top = to_pixel(base + ((float)letter.box.y / l->scale + size->shift), l->scale);

			quad(l->mesh, l->at.x + left, l->at.y + top, (float)letter.box.width / l->scale, (float)letter.box.height / l->scale, &letter,
				l->style->color);
		}
	}
	l->width = fmaxf(l->width, width);
	l->y = to_pixel(l->y + l->row, l->scale);
}

// Up to a new line in the text, as one line or, when it is too long, as more.
static void draw_paragraph(struct text *t, struct layout *l, int count)
{
	const struct placed *letters = t->line;
	const float room = roundf(l->style->wrap) + 0.5f;	// a width that was rounded down has to be enough next time
	struct breaks b = { -1, -1, -1, -1, -1, -1 };
	int start = 0;

	if (l->style->wrap > 0 && count > 0 && letters[count - 1].x + letters[count - 1].advance > room) {
		for (int i = 0; i < count; i++) {
			if (letters[i].x + letters[i].advance - letters[start].x > room) {
				const int last = best_break(&b, start);

				if (last >= 0) {
					draw_line(t, l, letters + start, last + 1 - start);
					start = last + 1;
				}
			}
			note_break(&b, i, letters[i].code, i + 1 < count ? letters[i + 1].code : 0);
		}
	}
	draw_line(t, l, letters + start, count - start);
}

static bool make_line_room(struct text *t, int count)
{
	const int room = t->line_room ? 2 * t->line_room : 256;
	struct placed *more;

	if (count < t->line_room)
		return true;
	more = realloc(t->line, (size_t)room * sizeof(*more));
	if (!more)
		return false;
	t->line = more;
	t->line_room = room;
	return true;
}

// Goes through the text, and draws it when there is a mesh. Returns its size. `columns`: NULL, or gets the places of the letters.
static struct point run(struct text *t, struct mesh *m, float scale, const struct text_style *style, struct point at, const char *s, size_t length,
	struct text_column *columns)
{
	struct layout l = { .mesh = m, .scale = scale, .style = style };
	const struct family *f;
	int count = 0;
	float x = 0;
	float left;			// of what lines are placed at
	float width;

	if (!known(t, style->family) || !(scale > 0) || !(style->size > 0))
		return (struct point){ 0, 0 };
	f = &t->families[style->family];
	for (int i = 0; i < f->count; i++)
		l.sizes[i] = size_of(t, f->faces[i], scale, style->size);
	l.height = style->line > 0 ? style->line : l.sizes[0].height;
	l.row = to_pixel(l.height, scale);
	l.at = (struct point){ to_pixel(at.x, scale), to_pixel(at.y, scale) };

	for (size_t i = 0; i < length;) {
		const uint32_t code = next_code(s, length, &i);
		const bool space = code == '\t' || code == 0x2009;
		struct placed p;

		if (code == '\n') {
			draw_paragraph(t, &l, count);
			count = 0;
			x = 0;
			continue;
		}
		if (invisible(code) || !make_line_room(t, count) ||
			!find_in_family(t, f, l.sizes, space ? ' ' : code, &p.letter, &p.which)) {
			if (columns)
				*columns++ = (struct text_column){ x, 0 };
			continue;
		}
		if (count > 0) {
			const struct letter *before = &t->line[count - 1].letter;
			const struct font *font = t->faces[p.letter.face].font;

			if (before->face == p.letter.face)
				x += (float)p.letter.pixels / font_height(font) * font_kerning(font, before->glyph, p.letter.glyph) / scale;
			x += style->spacing;
		}
		p.code = code;
		p.x = x;
		p.advance = p.letter.advance / scale;
		if (code == '\t')
			p.advance *= 4;
		else if (code == 0x2009)
			p.advance = fminf(l.sizes[p.which].height / 6.0f, p.advance * 0.5f);
		if (columns)
			*columns++ = (struct text_column){ x, p.advance };
		x = to_pixel(x + p.advance, scale);
		t->line[count++] = p;
	}
	draw_paragraph(t, &l, count);

	left = to_32nd(style->align * l.width);
	width = left + to_32nd((1 - style->align) * l.width);
	// A line of one letter can be wider than there is room; otherwise it is not said to be.
	if (style->wrap > 0 && l.width <= roundf(style->wrap) + 1)
		width = left + floorf((fminf(width, roundf(style->wrap)) - left) * 32.0f) / 32.0f;
	return (struct point){ width, to_32nd(l.y) };
}

struct point text_extent(struct text *t, float scale, const struct text_style *style, const char *s, size_t length)
{
	return run(t, NULL, scale, style, (struct point){ 0, 0 }, s, length, NULL);
}

struct point text_columns(struct text *t, float scale, const struct text_style *style, const char *s, size_t length, struct text_column *columns)
{
	return run(t, NULL, scale, style, (struct point){ 0, 0 }, s, length, columns);
}

void text_draw(struct text *t, const struct paint *p, const struct text_style *style, struct point at, const char *s, size_t length)
{
	run(t, p->mesh, p->scale, style, at, s, length, NULL);
}

float text_line_height(const struct text *t, float scale, const struct text_style *style)
{
	if (!known(t, style->family) || !(scale > 0))
		return 0;
	return size_of(t, t->families[style->family].faces[0], scale, style->size).height;
}

//
// Cut to the room
//

#define DOTS "\xe2\x80\xa6"

// The room that the dots take after this letter, or alone: with their distance to it.
static float dots_after(struct text *t, float scale, const struct text_style *style, const char *letter, size_t length)
{
	struct text_column c[8] = { { 0, 0 } };
	char s[8];
	size_t count = 0;

	if (length + 3 > sizeof(s))
		length = 0;
	memcpy(s, letter, length);
	memcpy(s + length, DOTS, 3);
	for (size_t i = 0; i < length + 3; count++)
		next_code(s, length + 3, &i);
	text_columns(t, scale, style, s, length + 3, c);
	if (count < 2)
		return c[0].width;
	return c[count - 1].x + c[count - 1].width - to_pixel(c[count - 2].x + c[count - 2].width, scale);
}

struct text_part text_fit(struct text *t, float scale, const struct text_style *style, const char *s, size_t length, float room,
	enum text_keep keep)
{
	const float most = roundf(room) + 0.5f;	// as for lines that are broken
	const char *line_end = length ? memchr(s, '\n', length) : NULL;
	const size_t line = line_end ? (size_t)(line_end - s) : length;
	struct text_part part = { 0, line, line < length };
	struct text_column *columns;
	size_t *starts;			// of the letters
	size_t count = 0;
	float end;

	if (line == 0 || !known(t, style->family) || !(scale > 0) || !(style->size > 0))
		return part;
	columns = malloc(line * sizeof(*columns));
	starts = malloc(line * sizeof(*starts));
	if (!columns || !starts) {
		free(columns);
		free(starts);
		return part;
	}
	text_columns(t, scale, style, s, line, columns);
	for (size_t i = 0; i < line; count++) {
		starts[count] = i;
		next_code(s, line, &i);
	}
	end = columns[count - 1].x + columns[count - 1].width;
	part.cut = part.cut || end > most;

	if (part.cut && keep == TEXT_KEEP_START) {
		// Letters go until the dots fit after the last one.
		for (; count > 0; count--) {
			const struct text_column *last = &columns[count - 1];
			const size_t from = starts[count - 1];

			if (last->x + last->width <= most && to_pixel(last->x + last->width, scale) + dots_after(t, scale, style, s + from, part.to - from) <= most)
				break;
			part.to = from;
		}
	} else if (part.cut) {
		const float dots = dots_after(t, scale, style, "", 0);
		size_t first = 0;

		while (first < count && dots + end - columns[first].x > most)
			first++;
		part.from = first < count ? starts[first] : line;
	}
	free(columns);
	free(starts);
	return part;
}
