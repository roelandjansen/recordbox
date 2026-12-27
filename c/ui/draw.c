#include "window_parts.h"

#include <stdlib.h>

// SDL's textures belong to one window, but the app's pictures are for all. So they are kept here, and go to a window when
// it needs them.
struct picture {
	uint64_t id;
	int w;
	int h;
	bool smooth;
	uint8_t *rgba;
	struct {
		SDL_Texture *texture;
		SDL_Rect stale;		// the part that has changed since; empty: none
	} of[WINDOWS_MAX];
};

static struct picture *pictures;
static size_t picture_count;
static size_t picture_room;

static SDL_FColor *colors;
static SDL_FPoint *points;
static size_t vertex_room;

static struct picture *find(uint64_t id)
{
	for (size_t i = 0; i < picture_count; i++) {
		if (pictures[i].id == id)
			return &pictures[i];
	}
	return NULL;
}

static void drop_textures(struct picture *p)
{
	for (int i = 0; i < WINDOWS_MAX; i++) {
		SDL_DestroyTexture(p->of[i].texture);
		p->of[i].texture = NULL;
	}
}

bool win_picture_new(uint64_t id, int32_t width, int32_t height, const uint8_t *rgba, bool smooth)
{
	struct picture *p = find(id);
	uint8_t *copy;
	size_t size;

	if (width <= 0 || height <= 0)
		return false;
	size = (size_t)width * (size_t)height * 4;
	copy = malloc(size);
	if (!copy)
		return false;
	SDL_memcpy(copy, rgba, size);

	if (!p) {
		if (picture_count == picture_room) {
			const size_t room = picture_room ? picture_room * 2 : 64;
			struct picture *more = realloc(pictures, room * sizeof(*more));

			if (!more) {
				free(copy);
				return false;
			}
			pictures = more;
			picture_room = room;
		}
		p = &pictures[picture_count++];
		*p = (struct picture){ .id = id };
	} else if (p->w == width && p->h == height && p->smooth == smooth) {
		for (int i = 0; i < WINDOWS_MAX; i++)
			p->of[i].stale = (SDL_Rect){ 0, 0, width, height };
	} else {
		drop_textures(p);
	}
	free(p->rgba);
	p->rgba = copy;
	p->w = width;
	p->h = height;
	p->smooth = smooth;
	return true;
}

bool win_picture_change(uint64_t id, const struct win_rect *part, const uint8_t *rgba)
{
	struct picture *p = find(id);
	const size_t line = (size_t)part->w * 4;

	if (!p || part->x < 0 || part->y < 0 || part->w <= 0 || part->h <= 0 || part->x > p->w - part->w || part->y > p->h - part->h)
		return false;
	for (int y = 0; y < part->h; y++)
		SDL_memcpy(p->rgba + ((size_t)(part->y + y) * (size_t)p->w + (size_t)part->x) * 4, rgba + (size_t)y * line, line);
	for (int i = 0; i < WINDOWS_MAX; i++) {
		const SDL_Rect r = { part->x, part->y, part->w, part->h };

		if (SDL_RectEmpty(&p->of[i].stale))
			p->of[i].stale = r;
		else
			SDL_GetRectUnion(&p->of[i].stale, &r, &p->of[i].stale);
	}
	return true;
}

void win_picture_free(uint64_t id)
{
	struct picture *p = find(id);

	if (!p)
		return;
	drop_textures(p);
	free(p->rgba);
	*p = pictures[--picture_count];
}

void draw_forget(struct win *w)
{
	for (size_t i = 0; i < picture_count; i++) {
		SDL_DestroyTexture(pictures[i].of[w->slot].texture);
		pictures[i].of[w->slot].texture = NULL;
	}
}

void draw_stop(void)
{
	while (picture_count > 0)
		win_picture_free(pictures[0].id);
	free(pictures);
	free(colors);
	free(points);
	pictures = NULL;
	colors = NULL;
	points = NULL;
	picture_room = 0;
	vertex_room = 0;
}

static SDL_Texture *texture_for(struct win *w, struct picture *p)
{
	SDL_Texture **t = &p->of[w->slot].texture;
	SDL_Rect *stale = &p->of[w->slot].stale;

	if (!*t) {
		*t = SDL_CreateTexture(w->renderer, SDL_PIXELFORMAT_RGBA32, SDL_TEXTUREACCESS_STATIC, p->w, p->h);
		if (!*t)
			return NULL;
		SDL_SetTextureBlendMode(*t, SDL_BLENDMODE_BLEND_PREMULTIPLIED);
		SDL_SetTextureScaleMode(*t, p->smooth ? SDL_SCALEMODE_LINEAR : SDL_SCALEMODE_NEAREST);
		*stale = (SDL_Rect){ 0, 0, p->w, p->h };
	}
	if (!SDL_RectEmpty(stale)) {
		SDL_UpdateTexture(*t, stale, p->rgba + ((size_t)stale->y * (size_t)p->w + (size_t)stale->x) * 4, p->w * 4);
		*stale = (SDL_Rect){ 0 };
	}
	return *t;
}

static bool make_room(size_t count)
{
	SDL_FColor *c;
	SDL_FPoint *q;

	if (count <= vertex_room)
		return true;
	count += count / 2;
	c = realloc(colors, count * sizeof(*c));
	if (c)
		colors = c;
	q = realloc(points, count * sizeof(*q));
	if (q)
		points = q;
	if (!c || !q)
		return false;
	vertex_room = count;
	return true;
}

bool win_draw_begin(struct win *w)
{
	SDL_SetRenderClipRect(w->renderer, NULL);
	SDL_SetRenderDrawColor(w->renderer, 0, 0, 0, 255);
	w->drawable = SDL_RenderClear(w->renderer);
	return w->drawable;
}

bool win_draw_mesh(struct win *w, const struct win_rect *clip, uint64_t picture, const struct win_vertex *vertices, size_t vertex_count,
	const uint32_t *indices, size_t index_count, float scale)
{
	struct picture *p = find(picture);
	const SDL_Rect rect = { clip->x, clip->y, clip->w, clip->h };
	SDL_Texture *texture;

	if (clip->w <= 0 || clip->h <= 0 || index_count == 0)
		return true;
	if (!p || !make_room(vertex_count) || vertex_count > INT32_MAX || index_count > INT32_MAX)
		return false;
	texture = texture_for(w, p);
	if (!texture)
		return false;
	for (size_t i = 0; i < vertex_count; i++) {
		const struct win_vertex *v = &vertices[i];

		points[i] = (SDL_FPoint){ v->x * scale, v->y * scale };
		colors[i] = (SDL_FColor){ (float)v->color[0] / 255.0f, (float)v->color[1] / 255.0f, (float)v->color[2] / 255.0f,
			(float)v->color[3] / 255.0f };
	}
	SDL_SetRenderClipRect(w->renderer, &rect);
	return SDL_RenderGeometryRaw(w->renderer, texture, &points->x, sizeof(*points), colors, sizeof(*colors), &vertices->u, sizeof(*vertices),
		(int)vertex_count, indices, (int)index_count, sizeof(*indices));
}

bool win_draw_read(struct win *w, uint8_t *rgba, int32_t width, int32_t height)
{
	SDL_Surface *s;
	bool ok;

	SDL_SetRenderClipRect(w->renderer, NULL);
	s = SDL_RenderReadPixels(w->renderer, NULL);
	ok = s && s->w == width && s->h == height &&
		SDL_ConvertPixels(width, height, s->format, s->pixels, s->pitch, SDL_PIXELFORMAT_RGBA32, rgba, width * 4);
	SDL_DestroySurface(s);
	return ok;
}

void win_draw_end(struct win *w)
{
	if (w->drawable)
		SDL_RenderPresent(w->renderer);
	w->drawable = false;
}
