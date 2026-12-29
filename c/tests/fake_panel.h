#pragma once

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../ui/panel.h"

//
// For the tests of panels: a program that has one mouse, and remembers what the panel asked for and told.
//

static int failures;

#define CHECK(ok) check((ok), #ok, __LINE__)

static void check(bool ok, const char *what, int line)
{
	if (!ok) {
		printf("line %d: %s\n", line, what);
		failures++;
	}
}

static inline uint8_t *read_file(const char *path)
{
	FILE *f = fopen(path, "rb");
	uint8_t *data = NULL;
	long size;

	if (!f)
		return NULL;
	if (fseek(f, 0, SEEK_END) == 0 && (size = ftell(f)) > 0 && fseek(f, 0, SEEK_SET) == 0) {
		data = malloc((size_t)size);
		if (data && fread(data, 1, (size_t)size, f) != (size_t)size) {
			free(data);
			data = NULL;
		}
	}
	fclose(f);
	return data;
}

// What the panel asked for and told.
struct seen {
	struct point click;		// where the mouse is, and clicks with the left button, or
	const struct panel_use *use;	// does this, if there is one
	char written[512];		// all texts, with a '|' after each
	float ends;			// the right end of the widest text that begins left of 200
	char tip[256];
	int controls;
};

static struct panel_use react(void *data, uint32_t id, struct rect r, uint32_t senses)
{
	struct seen *s = data;
	const bool on = s->click.x >= r.x0 && s->click.x <= r.x1 && s->click.y >= r.y0 && s->click.y <= r.y1;

	(void)id;
	s->controls++;
	if (s->use && on)
		return *s->use;
	return (struct panel_use){ .hovered = on, .pressed = on, .clicked = on && (senses & REACT_CLICK), .has_at = on, .at = s->click };
}

static inline float ease(void *data, uint32_t id, enum panel_ease how, bool on)
{
	(void)data;
	(void)id;
	(void)how;
	return on ? 1 : 0;
}

static inline bool mouse_in(void *data, struct rect r)
{
	const struct point at = ((struct seen *)data)->click;

	return at.x >= r.x0 && at.x <= r.x1 && at.y >= r.y0 && at.y <= r.y1;
}

static inline float glide(void *data, uint32_t id, float value, float far)
{
	(void)data;
	(void)id;
	(void)far;
	return value;
}

// The mouse moves every fader that it is on.
static inline bool slide(void *data, uint32_t id, struct rect r, float from, float to, bool across, float *value)
{
	const struct point at = ((struct seen *)data)->click;

	(void)id;
	if (!mouse_in(data, r))
		return false;
	*value = ((across ? at.x : at.y) - from) / (to - from);
	*value = *value < 0 ? 0 : *value > 1 ? 1 : *value;
	return true;
}

static void tip(void *data, uint32_t id, const char *text, size_t length)
{
	struct seen *s = data;

	(void)id;
	snprintf(s->tip, sizeof(s->tip), "%.*s", (int)length, text);
}

static void wrote(void *data, struct rect r, struct color color, const char *text, size_t length)
{
	struct seen *s = data;
	const size_t used = strlen(s->written);

	(void)color;
	snprintf(s->written + used, sizeof(s->written) - used, "%.*s|", (int)length, text);
	if (r.x0 < 1000 && r.x1 > s->ends)
		s->ends = r.x1;
}

// After a panel was shown in r: whether its parts are in order, and all is in its place. Then forgets the drawing.
static inline void check_panel(struct panel *p, struct rect r, uint32_t last_picture)
{
	uint32_t from = 0;

	CHECK(!p->mesh.failed && p->part_count >= 2 && p->part_count < PANEL_PARTS);
	for (uint32_t i = 0; i < p->part_count; i++) {
		CHECK(p->parts[i].start >= from && p->parts[i].start <= p->mesh.index_count);
		CHECK(p->parts[i].start % 3 == 0 && p->parts[i].picture <= last_picture);
		CHECK(i == 0 || p->parts[i].picture != p->parts[i - 1].picture || p->parts[i].cut || p->parts[i - 1].cut);
		from = p->parts[i].start;
	}
	for (size_t i = 0, part = 0; i < p->mesh.index_count; i++) {
		const struct vertex *v = &p->mesh.vertices[p->mesh.indices[i]];

		while (part + 1 < p->part_count && p->parts[part + 1].start <= i)
			part++;
		if (p->parts[part].cut)
			continue;
		CHECK(v->x >= r.x0 - 1 && v->x <= r.x1 + 1 && v->y >= r.y0 - 1 && v->y <= r.y1 + 1);
	}
	mesh_free(&p->mesh);
}
