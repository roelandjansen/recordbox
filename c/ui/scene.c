#include "scene.h"

#include <stdlib.h>
#include <string.h>

#include "color.h"

struct part {
	struct rect clip;
	uint64_t picture;

	//
	// Where its triangles are in the lists of the scene
	//
	size_t vertex;
	size_t vertex_count;
	size_t index;
	size_t index_count;
};

struct list {
	struct layer layer;
	struct part *parts;
	size_t count;
	size_t room;
};

struct scene {
	struct list *lists;
	size_t count;
	size_t room;

	//
	// The triangles of all of them
	//
	struct vertex *vertices;
	size_t vertex_count;
	size_t vertex_room;
	uint32_t *indices;
	size_t index_count;
	size_t index_room;
};

struct scene *scene_new(void)
{
	return calloc(1, sizeof(struct scene));
}

void scene_free(struct scene *s)
{
	if (!s)
		return;
	for (size_t i = 0; i < s->count; i++)
		free(s->lists[i].parts);
	free(s->lists);
	free(s->vertices);
	free(s->indices);
	free(s);
}

void scene_clear(struct scene *s)
{
	size_t kept = 0;

	// A layer that had nothing is gone.
	for (size_t i = 0; i < s->count; i++) {
		if (s->lists[i].count == 0) {
			free(s->lists[i].parts);
			continue;
		}
		s->lists[kept] = s->lists[i];
		s->lists[kept++].count = 0;
	}
	s->count = kept;
	s->vertex_count = 0;
	s->index_count = 0;
}

// Room for `more` after the `count` that are there, each `size` bytes. False: no memory; what is there stays.
static bool grow(void **all, size_t *room, size_t count, size_t more, size_t size)
{
	size_t want = *room ? *room : 16;
	void *p;

	if (count + more <= *room)
		return true;
	while (want < count + more)
		want *= 2;
	p = realloc(*all, want * size);
	if (!p)
		return false;
	*all = p;
	*room = want;
	return true;
}

static struct list *find(const struct scene *s, struct layer a)
{
	for (size_t i = 0; i < s->count; i++) {
		if (s->lists[i].layer.id == a.id && s->lists[i].layer.kind == a.kind)
			return &s->lists[i];
	}
	return NULL;
}

static struct color mixed_half(struct color c, struct color to)
{
	if (c.a == 0)
		return (struct color){ c.r / 2, c.g / 2, c.b / 2, 0 };
	if (c.a < 170) {
		const uint8_t part = (uint8_t)(2 * 255 / c.a);

		return (struct color){
			(uint8_t)(c.r / 2 + to.r / part),
			(uint8_t)(c.g / 2 + to.g / part),
			(uint8_t)(c.b / 2 + to.b / part),
			c.a / 2,
		};
	}
	return (struct color){ (uint8_t)(c.r / 2 + to.r / 2), (uint8_t)(c.g / 2 + to.g / 2), (uint8_t)(c.b / 2 + to.b / 2), c.a };
}

// Copies the triangles of the shape, in this look. One that does not show, or for which there is no memory, has none.
static struct part take(struct scene *s, const struct scene_shape *shape, struct scene_look look)
{
	struct part p = { .clip = shape->clip, .picture = shape->picture, .vertex = s->vertex_count, .index = s->index_count };
	const bool mixes = !color_same(look.toward, COLOR_NONE);

	if (shape->vertex_count == 0 || shape->index_count == 0 || look.opacity <= 0)
		return p;
	if (!grow((void **)&s->vertices, &s->vertex_room, s->vertex_count, shape->vertex_count, sizeof(*s->vertices)) ||
		!grow((void **)&s->indices, &s->index_room, s->index_count, shape->index_count, sizeof(*s->indices)))
		return p;
	memcpy(s->vertices + s->vertex_count, shape->vertices, shape->vertex_count * sizeof(*s->vertices));
	memcpy(s->indices + s->index_count, shape->indices, shape->index_count * sizeof(*s->indices));
	for (size_t i = 0; (mixes || look.opacity < 1) && i < shape->vertex_count; i++) {
		struct color *c = &s->vertices[s->vertex_count + i].color;

		if (mixes)
			*c = mixed_half(*c, look.toward);
		if (look.opacity < 1)
			*c = color_dim(*c, look.opacity);
	}
	p.vertex_count = shape->vertex_count;
	p.index_count = shape->index_count;
	s->vertex_count += p.vertex_count;
	s->index_count += p.index_count;
	return p;
}

size_t scene_add(struct scene *s, struct layer layer, const struct scene_shape *shape, struct scene_look look)
{
	struct list *l = find(s, layer);

	if (!l) {
		if (!grow((void **)&s->lists, &s->room, s->count, 1, sizeof(*s->lists)))
			return SCENE_NONE;
		l = &s->lists[s->count++];
		*l = (struct list){ .layer = layer };
	}
	if (!grow((void **)&l->parts, &l->room, l->count, 1, sizeof(*l->parts)))
		return SCENE_NONE;
	l->parts[l->count] = take(s, shape, look);
	return l->count++;
}

void scene_set(struct scene *s, struct layer layer, size_t n, const struct scene_shape *shape, struct scene_look look)
{
	struct list *l = find(s, layer);

	if (l && n < l->count)
		l->parts[n] = take(s, shape, look);
}

static void show_list(const struct scene *s, const struct list *l, void (*show)(void *to, const struct scene_shape *shape), void *to)
{
	for (size_t i = 0; i < l->count; i++) {
		const struct part *p = &l->parts[i];
		const struct scene_shape shape = {
			.clip = p->clip,
			.picture = p->picture,
			.vertices = s->vertices + p->vertex,
			.vertex_count = p->vertex_count,
			.indices = s->indices + p->index,
			.index_count = p->index_count,
		};

		if (p->index_count > 0)
			show(to, &shape);
	}
}

static bool in_order(const struct layer *order, size_t count, struct layer a)
{
	for (size_t i = 0; i < count; i++) {
		if (order[i].id == a.id && order[i].kind == a.kind)
			return true;
	}
	return false;
}

void scene_show(const struct scene *s, const struct layer *order, size_t count, void (*show)(void *to, const struct scene_shape *shape),
	void *to)
{
	for (uint32_t kind = LAYER_BACK; kind <= LAYER_DEBUG; kind++) {
		for (size_t i = 0; i < count; i++) {
			const struct list *l = order[i].kind == kind ? find(s, order[i]) : NULL;

			if (l)
				show_list(s, l, show, to);
		}
		for (size_t i = 0; i < s->count; i++) {
			if (s->lists[i].layer.kind == kind && !in_order(order, count, s->lists[i].layer))
				show_list(s, &s->lists[i], show, to);
		}
	}
}
