#include "library.h"

#include <stdlib.h>

static int by_value(const void *a, const void *b)
{
	const uint32_t *x = a;
	const uint32_t *y = b;

	return (*x > *y) - (*x < *y);
}

static bool has_id(const uint32_t *ids, size_t count, uint32_t id)
{
	return count && bsearch(&id, ids, count, sizeof(*ids), by_value);
}

size_t library_sort_ids(uint32_t *ids, size_t count)
{
	size_t n = 0;

	if (count)
		qsort(ids, count, sizeof(*ids), by_value);
	for (size_t i = 0; i < count; i++) {
		if (n == 0 || ids[n - 1] != ids[i])
			ids[n++] = ids[i];
	}
	return n;
}

// The order of the nodes in their folders.
struct place {
	uint32_t parent;
	uint32_t seq;
	uint32_t id;
	size_t index;
};

static int by_place(const void *a, const void *b)
{
	const struct place *x = a;
	const struct place *y = b;

	if (x->parent != y->parent)
		return x->parent < y->parent ? -1 : 1;
	if (x->seq != y->seq)
		return x->seq < y->seq ? -1 : 1;
	return (x->id > y->id) - (x->id < y->id);
}

// Numbers the nodes in each folder from 0 again.
static void close_gaps(struct library *lib)
{
	struct place *places = calloc(lib->node_count + 1, sizeof(*places));

	if (!places) {
		lib->failed = true;
		return;
	}
	for (size_t i = 0; i < lib->node_count; i++)
		places[i] = (struct place){ lib->nodes[i].parent, lib->nodes[i].seq, lib->nodes[i].id, i };
	qsort(places, lib->node_count, sizeof(*places), by_place);
	for (size_t i = 0; i < lib->node_count; i++) {
		const bool first = i == 0 || places[i].parent != places[i - 1].parent;

		lib->nodes[places[i].index].seq = first ? 0 : lib->nodes[places[i - 1].index].seq + 1;
	}
	free(places);
}

uint32_t *library_remove_nodes(struct library *lib, const uint32_t *ids, size_t count, size_t *track_count)
{
	uint32_t *doomed = calloc(count + lib->node_count + 1, sizeof(*doomed));
	size_t doomed_count = count;
	size_t entries = 0;

	*track_count = 0;
	if (!doomed) {
		lib->failed = true;
		return NULL;
	}
	for (size_t i = 0; i < count; i++)
		doomed[i] = ids[i];
	doomed_count = library_sort_ids(doomed, doomed_count);

	// What is in a folder that goes, goes too: until nothing is added any more.
	for (size_t before = SIZE_MAX; before != doomed_count;) {
		size_t n = doomed_count;

		before = doomed_count;
		for (size_t i = 0; i < lib->node_count; i++) {
			const struct lib_node *node = &lib->nodes[i];

			if (has_id(doomed, before, node->parent) && !has_id(doomed, before, node->id) && n < count + lib->node_count)
				doomed[n++] = node->id;
		}
		doomed_count = library_sort_ids(doomed, n);
	}

	for (size_t i = 0; i < lib->node_count; i++) {
		if (has_id(doomed, doomed_count, lib->nodes[i].id))
			entries += lib->nodes[i].entry_count;
	}

	uint32_t *tracks = library_ids(lib, entries);
	size_t kept = 0;
	size_t n = 0;
	for (size_t i = 0; i < lib->node_count && !lib->failed; i++) {
		const struct lib_node node = lib->nodes[i];

		if (!has_id(doomed, doomed_count, node.id)) {
			lib->nodes[kept++] = node;
			continue;
		}
		for (size_t k = 0; k < node.entry_count; k++)
			tracks[n++] = node.entries[k];
	}
	free(doomed);
	if (lib->failed)
		return NULL;
	lib->node_count = kept;
	close_gaps(lib);
	*track_count = library_sort_ids(tracks, n);
	return tracks;
}

size_t library_unused_tracks(struct library *lib, uint32_t *ids, size_t count)
{
	size_t entries = 0;
	size_t n = 0;

	for (size_t i = 0; i < lib->node_count; i++)
		entries += lib->nodes[i].entry_count;

	uint32_t *used = calloc(entries + 1, sizeof(*used));
	if (!used) {
		lib->failed = true;
		return 0;
	}
	entries = 0;
	for (size_t i = 0; i < lib->node_count; i++) {
		for (size_t k = 0; k < lib->nodes[i].entry_count; k++)
			used[entries++] = lib->nodes[i].entries[k];
	}
	entries = library_sort_ids(used, entries);
	for (size_t i = 0; i < count; i++) {
		if (!has_id(used, entries, ids[i]))
			ids[n++] = ids[i];
	}
	free(used);
	return n;
}

static size_t remove_ids(uint32_t *list, size_t list_count, const uint32_t *ids, size_t count)
{
	size_t n = 0;

	for (size_t i = 0; i < list_count; i++) {
		if (!has_id(ids, count, list[i]))
			list[n++] = list[i];
	}
	return n;
}

size_t library_remove_tracks(struct library *lib, const uint32_t *ids, size_t count)
{
	const size_t before = lib->track_count;
	size_t kept = 0;

	for (size_t i = 0; i < before; i++) {
		if (has_id(ids, count, lib->tracks[i].id))
			continue;
		if (kept != i)
			lib->tracks[kept] = lib->tracks[i];
		kept++;
	}
	lib->track_count = kept;
	for (size_t i = 0; i < lib->node_count; i++)
		lib->nodes[i].entry_count = remove_ids(lib->nodes[i].entries, lib->nodes[i].entry_count, ids, count);
	for (size_t i = 0; i < lib->history_count; i++)
		lib->histories[i].entry_count = remove_ids(lib->histories[i].entries, lib->histories[i].entry_count, ids, count);
	return before - kept;
}

size_t library_remove_histories(struct library *lib, const uint32_t *ids, size_t count)
{
	const size_t before = lib->history_count;
	size_t kept = 0;

	for (size_t i = 0; i < before; i++) {
		bool gone = false;

		for (size_t k = 0; k < count && !gone; k++)
			gone = lib->histories[i].id == ids[k];
		if (!gone)
			lib->histories[kept++] = lib->histories[i];
	}
	lib->history_count = kept;
	return before - kept;
}
