#include "library.h"

#include <stdlib.h>
#include <string.h>

#define BLOCK_SIZE 65536

struct lib_block {
	struct lib_block *next;
	size_t used;
	size_t size;
	max_align_t data[];
};

static void *take(struct library *lib, size_t len)
{
	struct lib_block *b = lib->blocks;

	if (lib->failed || len > SIZE_MAX / 2) {
		lib->failed = true;
		return NULL;
	}
	len = (len + sizeof(max_align_t) - 1) / sizeof(max_align_t) * sizeof(max_align_t);
	if (!b || len > b->size - b->used) {
		size_t size = len > BLOCK_SIZE ? len : BLOCK_SIZE;

		b = malloc(sizeof(*b) + size);
		if (!b) {
			lib->failed = true;
			return NULL;
		}
		b->next = lib->blocks;
		b->used = 0;
		b->size = size;
		lib->blocks = b;
	}

	void *p = (char *)b->data + b->used;
	b->used += len;
	return p;
}

void library_free(struct library *lib)
{
	while (lib->blocks) {
		struct lib_block *next = lib->blocks->next;

		free(lib->blocks);
		lib->blocks = next;
	}
	for (size_t i = 0; i <= PDB_HISTORY; i++)
		buf_free(&lib->pages[i]);
	for (size_t i = 0; i < LIBRARY_TAG_TABLES; i++)
		buf_free(&lib->tag_pages[i]);
	free(lib->tracks);
	free(lib->nodes);
	free(lib->histories);
	free(lib->tags);
	memset(lib, 0, sizeof(*lib));
}

struct text library_text(struct library *lib, const void *s, size_t len)
{
	char *p = len ? take(lib, len) : NULL;

	if (!p)
		return (struct text){ 0 };
	memcpy(p, s, len);
	return (struct text){ p, len };
}

struct text library_join(struct library *lib, struct text a, struct text b)
{
	char *p = b.len < SIZE_MAX - a.len ? take(lib, a.len + b.len + 1) : NULL;

	if (!p)
		return (struct text){ "", 0 };
	if (a.len)
		memcpy(p, a.s, a.len);
	if (b.len)
		memcpy(p + a.len, b.s, b.len);
	p[a.len + b.len] = 0;
	return (struct text){ p, a.len + b.len };
}

uint32_t *library_ids(struct library *lib, size_t count)
{
	uint32_t *ids;

	if (count == 0)
		return NULL;
	if (count > SIZE_MAX / sizeof(*ids)) {
		lib->failed = true;
		return NULL;
	}
	ids = take(lib, count * sizeof(*ids));
	if (ids)
		memset(ids, 0, count * sizeof(*ids));
	return ids;
}

// Makes room for one more item in a list whose room is always the next power of two.
static void *add(struct library *lib, void *list, size_t *count, size_t size)
{
	char *items = list;

	if (lib->failed)
		return NULL;
	if ((*count & (*count - 1)) == 0) {
		size_t room = *count ? *count * 2 : 1;

		items = room > SIZE_MAX / 2 / size ? NULL : realloc(list, room * size);
		if (!items) {
			lib->failed = true;
			return NULL;
		}
	}
	memset(items + *count * size, 0, size);
	(*count)++;
	return items;
}

struct lib_track *library_add_track(struct library *lib)
{
	struct lib_track *p = add(lib, lib->tracks, &lib->track_count, sizeof(*p));

	if (!p)
		return NULL;
	lib->tracks = p;
	return &p[lib->track_count - 1];
}

struct lib_node *library_add_node(struct library *lib)
{
	struct lib_node *p = add(lib, lib->nodes, &lib->node_count, sizeof(*p));

	if (!p)
		return NULL;
	lib->nodes = p;
	return &p[lib->node_count - 1];
}

struct lib_history *library_add_history(struct library *lib)
{
	struct lib_history *p = add(lib, lib->histories, &lib->history_count, sizeof(*p));

	if (!p)
		return NULL;
	lib->histories = p;
	return &p[lib->history_count - 1];
}

struct lib_tag *library_add_tag(struct library *lib)
{
	struct lib_tag *p = add(lib, lib->tags, &lib->tag_count, sizeof(*p));

	if (!p)
		return NULL;
	lib->tags = p;
	return &p[lib->tag_count - 1];
}

struct lib_track *library_find_track(const struct library *lib, uint32_t id)
{
	size_t from = 0;
	size_t to = lib->track_count;

	while (from < to) {
		size_t mid = from + (to - from) / 2;

		if (lib->tracks[mid].id < id)
			from = mid + 1;
		else
			to = mid;
	}
	return from < lib->track_count && lib->tracks[from].id == id ? &lib->tracks[from] : NULL;
}
