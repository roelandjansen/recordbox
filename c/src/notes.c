#include "notes.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "json.h"

// Reads a note of a drive that is not open.
static bool load(struct buf *out, const char *root, struct text path)
{
	struct drive d;

	return drive_open(&d, root) && drive_load(&d, path, out) && !out->failed;
}

static bool save(const char *root, struct text path, const struct buf *data)
{
	struct drive d;

	return drive_open(&d, root) && drive_note(&d, path, data, false);
}

// Whether a field is there for the first time. Which of two is meant cannot be known.
static bool first(unsigned *seen, unsigned bit)
{
	const bool ok = !(*seen & bit);

	*seen |= bit;
	return ok;
}

// ---------------------------------------------------------------------------------------
// Background
// ---------------------------------------------------------------------------------------

struct reading_background {
	uint8_t color;
	unsigned seen;
};

static bool read_background(void *context, struct text name, struct json *in)
{
	struct reading_background *to = context;
	int64_t n;

	if (!text_equal(name, TEXT("bg_color")))
		return json_skip(in);
	if (!first(&to->seen, 1) || !json_whole(in, 0, UINT8_MAX, &n))
		return false;
	to->color = (uint8_t)n;
	return true;
}

bool notes_background_read(uint8_t *color, const uint8_t *data, size_t len)
{
	struct json in = { data, data + len };
	struct reading_background to = { 0 };
	const bool ok = len && json_object(&in, read_background, &to) && json_end(&in);

	*color = ok ? to.color : 0;
	return ok;
}

void notes_background_write(struct buf *out, uint8_t color)
{
	char s[32];

	buf_add(out, s, (size_t)snprintf(s, sizeof(s), "{\n  \"bg_color\": %u\n}", (unsigned)color));
}

uint8_t notes_background(const char *root)
{
	struct buf b = { 0 };
	uint8_t color = 0;

	if (load(&b, root, TEXT(NOTES_PROPS)))
		(void)notes_background_read(&color, b.data, b.len);
	buf_free(&b);
	return color;
}

bool notes_set_background(const char *root, uint8_t color)
{
	struct buf b = { 0 };

	notes_background_write(&b, color);
	const bool ok = save(root, TEXT(NOTES_PROPS), &b);
	buf_free(&b);
	return ok;
}

// ---------------------------------------------------------------------------------------
// Synchronizing
// ---------------------------------------------------------------------------------------

struct reading_sync {
	struct sync_note *note;
	int64_t *playlists;
	size_t room;
	struct buf library;
	unsigned seen;
};

static bool read_playlists(struct reading_sync *to, struct json *in)
{
	bool more;

	if (!json_take(in, '['))
		return false;
	more = !json_take(in, ']');
	while (more) {
		int64_t id;

		if (!json_whole(in, INT64_MIN, INT64_MAX, &id))
			return false;
		if (to->note->playlist_count == to->room) {
			const size_t room = to->room ? 2 * to->room : 16;
			int64_t *list = realloc(to->playlists, room * sizeof(*list));

			if (!list)
				return false;
			to->playlists = list;
			to->room = room;
		}
		to->playlists[to->note->playlist_count++] = id;
		more = json_take(in, ',');
		if (!more && !json_take(in, ']'))
			return false;
	}
	return true;
}

static bool read_sync(void *context, struct text name, struct json *in)
{
	struct reading_sync *to = context;

	if (text_equal(name, TEXT("all")))
		return first(&to->seen, 1) && json_bool(in, &to->note->all);
	if (text_equal(name, TEXT("playlists")))
		return first(&to->seen, 2) && read_playlists(to, in);
	if (text_equal(name, TEXT("auto")))
		return first(&to->seen, 4) && json_bool(in, &to->note->automatic);
	if (text_equal(name, TEXT("cues")))
		return first(&to->seen, 8) && json_bool(in, &to->note->cues);
	if (text_equal(name, TEXT("library")))
		return first(&to->seen, 16) && json_text(in, &to->library);
	return json_skip(in);
}

bool notes_sync_read(struct sync_note *note, const uint8_t *data, size_t len)
{
	struct json in = { data, data + len };
	struct reading_sync to = { .note = note };

	*note = (struct sync_note){ .cues = true };
	const bool ok = len && json_object(&in, read_sync, &to) && json_end(&in) && !to.library.failed;

	// The note takes both.
	note->playlists = to.playlists;
	note->library = (struct text){ (const char *)to.library.data, to.library.len };
	return ok;
}

void notes_free_sync(struct sync_note *note)
{
	free((void *)note->playlists);
	free((void *)note->library.s);
	*note = (struct sync_note){ 0 };
}

static void write_bool(struct buf *out, const char *name, bool value)
{
	char s[32];

	buf_add(out, s, (size_t)snprintf(s, sizeof(s), "  \"%s\": %s,\n", name, value ? "true" : "false"));
}

void notes_sync_write(struct buf *out, const struct sync_note *note)
{
	static const char list[] = "  \"playlists\": [";
	static const char library[] = "  \"library\": ";
	char s[32];

	buf_add(out, "{\n", 2);
	write_bool(out, "all", note->all);
	buf_add(out, list, strlen(list));
	for (size_t i = 0; i < note->playlist_count; i++)
		buf_add(out, s, (size_t)snprintf(s, sizeof(s), "%s\n    %lld", i ? "," : "", (long long)note->playlists[i]));
	if (note->playlist_count)
		buf_add(out, "\n  ", 3);
	buf_add(out, "],\n", 3);
	write_bool(out, "auto", note->automatic);
	write_bool(out, "cues", note->cues);
	buf_add(out, library, strlen(library));
	json_write_text(out, note->library);
	buf_add(out, "\n}", 2);
}

bool notes_sync(struct sync_note *note, const char *root)
{
	struct buf b = { 0 };

	*note = (struct sync_note){ 0 };
	const bool ok = load(&b, root, TEXT(NOTES_SYNC)) && notes_sync_read(note, b.data, b.len);
	buf_free(&b);
	return ok;
}

bool notes_set_sync(const char *root, const struct sync_note *note)
{
	struct buf b = { 0 };

	notes_sync_write(&b, note);
	const bool ok = save(root, TEXT(NOTES_SYNC), &b);
	buf_free(&b);
	return ok;
}

// ---------------------------------------------------------------------------------------
// Playlists
// ---------------------------------------------------------------------------------------

static bool read_id(struct text t, int64_t *id)
{
	const bool minus = t.len && t.s[0] == '-';
	uint64_t n = 0;

	if (t.len == minus || t.len > 19u + minus)
		return false;
	for (size_t i = minus; i < t.len; i++) {
		if (t.s[i] < '0' || t.s[i] > '9')
			return false;
		n = n * 10 + (uint64_t)(t.s[i] - '0');
	}
	if (n > INT64_MAX)
		return false;
	*id = minus ? -(int64_t)n : (int64_t)n;
	return true;
}

struct node_link *notes_read_links(const struct records *r, size_t more, size_t *count)
{
	struct node_link *links = calloc(r->count + more + 1, sizeof(*links));

	*count = 0;
	for (size_t i = 0; links && i < r->count; i++) {
		const struct text value = r->list[i].value;
		uint32_t node = 0;

		for (size_t k = 0; k < value.len; k++)
			node = node * 10 + (uint32_t)(value.s[k] - '0');
		if (read_id(r->list[i].key, &links[*count].id))
			links[(*count)++].node = node;
	}
	return links;
}

struct node_link *notes_load_links(const struct drive *d, struct library *lib, size_t more, size_t *count)
{
	struct records r = { 0 };

	*count = 0;
	records_load(&r, lib, d, TEXT(NOTES_LINKS), RECORD_NUMBERS);
	struct node_link *links = lib->failed ? NULL : notes_read_links(&r, more, count);
	records_free(&r);
	return links;
}

struct node_link *notes_links(const char *root, size_t *count)
{
	struct library lib = { 0 };
	struct drive d;

	*count = 0;
	struct node_link *links = drive_open(&d, root) ? notes_load_links(&d, &lib, 0, count) : NULL;
	library_free(&lib);
	return links;
}
