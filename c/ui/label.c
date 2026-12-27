#include "label.h"

#include <math.h>

static struct text_style text_style(const struct text *t, float scale, const struct label_style *l)
{
	const float pixels = l->height * scale;
	struct text_style s = { .family = l->family, .size = text_size_for(t, l->family, l->height), .line = l->height, .color = l->color };

	// Letters are drawn at a whole number of pixels, which makes a line up to some percents too short or too long. That is put
	// back between the letters; those of Arial are 0.52 em wide on average.
	if (pixels >= 1)
		s.spacing = (pixels / roundf(pixels) - 1.0f) * 0.52f * s.size;
	return s;
}

struct point label_extent(struct text *t, float scale, const struct label_style *style, const char *s, size_t length)
{
	const struct text_style how = text_style(t, scale, style);
	float lines = 1;

	for (size_t i = 0; i < length; i++)
		lines += s[i] == '\n';
	return (struct point){ text_extent(t, scale, &how, s, length).x, lines * style->height };
}

void label_draw_at(struct text *t, const struct paint *p, const struct label_style *style, struct point at, const char *s, size_t length)
{
	const struct text_style how = text_style(t, p->scale, style);

	text_draw(t, p, &how, at, s, length);
}

struct rect label_draw(struct text *t, const struct paint *p, const struct label_style *style, struct rect box, enum label_place place,
	const char *s, size_t length)
{
	const struct point size = label_extent(t, p->scale, style, s, length);
	struct point at = { box.x0, box.y0 };

	if (place == LABEL_CENTER)
		at.x = (box.x0 + box.x1) / 2 - size.x / 2;
	else if (place == LABEL_RIGHT || place == LABEL_TOP_RIGHT)
		at.x = box.x1 - size.x;
	if (place != LABEL_TOP_LEFT && place != LABEL_TOP_RIGHT)
		at.y = (box.y0 + box.y1) / 2 - size.y / 2;
	// Measured on pictures of rekordbox: bold text is a bit lower than the rounding to pixels puts it.
	if (style->bold)
		at.y += 0.5f;
	label_draw_at(t, p, style, at, s, length);
	return (struct rect){ at.x, at.y, at.x + size.x, at.y + size.y };
}
