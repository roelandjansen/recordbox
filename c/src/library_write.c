#include "library.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"

#define COUNT(a) (sizeof(a) / sizeof(*(a)))

// Values every export of a new library carries in its header.
#define HEADER_UNKNOWN 5
#define HEADER_SEQUENCE 20

// ---------------------------------------------------------------------------------------
// Rows every export carries (browse categories and menus), as observed in real exports
// ---------------------------------------------------------------------------------------

struct column {
	uint16_t id;
	uint16_t kind;
	const char *name;
};

static const struct column columns[] = {
	{ 1, 0x80, "GENRE" },
	{ 2, 0x81, "ARTIST" },
	{ 3, 0x82, "ALBUM" },
	{ 4, 0x83, "TRACK" },
	{ 5, 0x85, "BPM" },
	{ 6, 0x86, "RATING" },
	{ 7, 0x87, "YEAR" },
	{ 8, 0x88, "REMIXER" },
	{ 9, 0x89, "LABEL" },
	{ 10, 0x8a, "ORIGINAL ARTIST" },
	{ 11, 0x8b, "KEY" },
	{ 12, 0x8d, "CUE" },
	{ 13, 0x8e, "COLOR" },
	{ 14, 0x92, "TIME" },
	{ 15, 0x93, "BITRATE" },
	{ 16, 0x94, "FILE NAME" },
	{ 17, 0x84, "PLAYLIST" },
	{ 18, 0x98, "HOT CUE BANK" },
	{ 19, 0x95, "HISTORY" },
	{ 20, 0x91, "SEARCH" },
	{ 21, 0x96, "COMMENTS" },
	{ 22, 0x8c, "DATE ADDED" },
	{ 23, 0x97, "DJ PLAY COUNT" },
	{ 24, 0x90, "FOLDER" },
	{ 25, 0xa1, "DEFAULT" },
	{ 26, 0xa2, "ALPHABET" },
	{ 27, 0xaa, "MATCHING" },
};

// Categories: column id, kind, 0x63 or a sort, visibility (1: hidden), position.
#define MENU_ROW 8
static const uint8_t menu[][MENU_ROW] = {
	{ 1, 0, 1, 0, 0x63, 1, 0, 0 },
	{ 5, 0, 6, 0, 5, 1, 0, 0 },
	{ 6, 0, 7, 0, 0x63, 1, 0, 0 },
	{ 7, 0, 8, 0, 0x63, 1, 0, 0 },
	{ 8, 0, 9, 0, 0x63, 1, 0, 0 },
	{ 9, 0, 10, 0, 0x63, 1, 0, 0 },
	{ 10, 0, 11, 0, 0x63, 1, 0, 0 },
	{ 13, 0, 15, 0, 0x63, 1, 0, 0 },
	{ 14, 0, 19, 0, 4, 1, 0, 0 },
	{ 15, 0, 20, 0, 6, 1, 0, 0 },
	{ 16, 0, 21, 0, 0x63, 1, 0, 0 },
	{ 18, 0, 23, 0, 0x63, 1, 0, 0 },
	{ 2, 0, 2, 0, 2, 0, 1, 0 },
	{ 3, 0, 3, 0, 3, 0, 2, 0 },
	{ 4, 0, 4, 0, 1, 0, 3, 0 },
	{ 11, 0, 12, 0, 0x63, 0, 4, 0 },
	{ 17, 0, 5, 0, 0x63, 0, 5, 0 },
	{ 19, 0, 22, 0, 0x63, 0, 6, 0 },
	{ 20, 0, 18, 0, 0x63, 0, 7, 0 },
	{ 27, 0, 26, 0, 0x63, 2, 8, 0 },
	{ 24, 0, 17, 0, 0x63, 0, 9, 0 },
	{ 22, 0, 27, 0, 0x63, 0, 10, 0 },
};

// Sort options: column id, kind, hidden, position.
static const uint8_t sorts[][MENU_ROW] = {
	{ 1, 0, 6, 0, 1, 0, 0, 0 },
	{ 21, 0, 7, 0, 1, 0, 0, 0 },
	{ 14, 0, 8, 0, 1, 0, 0, 0 },
	{ 8, 0, 9, 0, 1, 0, 0, 0 },
	{ 9, 0, 10, 0, 1, 0, 0, 0 },
	{ 10, 0, 11, 0, 1, 0, 0, 0 },
	{ 15, 0, 13, 0, 1, 0, 0, 0 },
	{ 13, 0, 15, 0, 1, 0, 0, 0 },
	{ 23, 0, 16, 0, 1, 0, 0, 0 },
	{ 22, 0, 17, 0, 1, 0, 0, 0 },
	{ 25, 0, 0, 0, 0, 1, 0, 0 },
	{ 26, 0, 1, 0, 0, 2, 0, 0 },
	{ 2, 0, 2, 0, 0, 3, 0, 0 },
	{ 3, 0, 3, 0, 0, 4, 0, 0 },
	{ 5, 0, 4, 0, 0, 5, 0, 0 },
	{ 6, 0, 5, 0, 0, 6, 0, 0 },
	{ 11, 0, 12, 0, 0, 7, 0, 0 },
};

// What a player always offers.
static const uint16_t fixed_categories[] = { 4, 17, 19, 20, 24 };
static const uint16_t fixed_sorts[] = { 25, 26 };

static const struct text default_colors[TRACK_COLORS] = {
	{ "Pink", 4 }, { "Red", 3 }, { "Orange", 6 }, { "Yellow", 6 }, { "Green", 5 }, { "Aqua", 4 }, { "Blue", 4 }, { "Purple", 6 },
};

// ---------------------------------------------------------------------------------------
// Lists of rows
// ---------------------------------------------------------------------------------------

struct rows {
	struct buf data;
	struct buf ends;		// size_t: where each row ends in `data`
	struct pdb_bytes *list;		// made by finish_rows()
	size_t count;
};

static void end_row(struct rows *r)
{
	buf_add(&r->ends, &r->data.len, sizeof(r->data.len));
	r->count++;
}

static void add_u16(struct rows *r, uint16_t v)
{
	uint8_t b[2];

	put_le16(b, v);
	buf_add(&r->data, b, sizeof(b));
}

static void add_u32(struct rows *r, uint32_t v)
{
	uint8_t b[4];

	put_le32(b, v);
	buf_add(&r->data, b, sizeof(b));
}

static bool finish_rows(struct rows *r)
{
	size_t from = 0;

	if (r->data.failed || r->ends.failed)
		return false;
	r->list = calloc(r->count + 1, sizeof(*r->list));
	if (!r->list)
		return false;
	for (size_t i = 0; i < r->count; i++) {
		size_t end;

		memcpy(&end, r->ends.data + i * sizeof(end), sizeof(end));
		r->list[i] = (struct pdb_bytes){ r->data.data + from, end - from };
		from = end;
	}
	return true;
}

static void free_rows(struct rows *r)
{
	buf_free(&r->data);
	buf_free(&r->ends);
	free(r->list);
}

// ---------------------------------------------------------------------------------------
// Numbering of names: the first new name gets 1
// ---------------------------------------------------------------------------------------

struct numbered {
	struct text text;
	uint32_t artist;		// albums only
};

struct numbers {
	struct numbered *list;
	size_t count;
	uint32_t *slots;		// hash table of numbers, twice the room of `list`
	size_t room;			// a power of two
};

static size_t slot_of(const struct numbers *n, struct text t, uint32_t artist)
{
	size_t mask = n->room * 2 - 1;
	size_t at = (text_hash(t) ^ artist * 2654435761u) & mask;

	while (n->slots[at]) {
		const struct numbered *other = &n->list[n->slots[at] - 1];

		if (other->artist == artist && text_equal(other->text, t))
			break;
		at = (at + 1) & mask;
	}
	return at;
}

static bool grow_numbers(struct numbers *n)
{
	size_t room = n->room ? n->room * 2 : 64;
	struct numbered *list = realloc(n->list, room * sizeof(*list));

	if (!list)
		return false;
	n->list = list;

	uint32_t *slots = calloc(room * 2, sizeof(*slots));
	if (!slots)
		return false;
	free(n->slots);
	n->slots = slots;
	n->room = room;
	for (size_t i = 0; i < n->count; i++)
		n->slots[slot_of(n, list[i].text, list[i].artist)] = (uint32_t)i + 1;
	return true;
}

static void free_numbers(struct numbers *n)
{
	free(n->list);
	free(n->slots);
}

// ---------------------------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------------------------

struct writer {
	const struct library *lib;
	struct text date;
	struct rows rows[PDB_HISTORY + 1];
	struct numbers numbers[PDB_ARTWORK + 1];
	struct buf history;
	enum pdb_status status;
};

static void fail(struct writer *w, enum pdb_status status)
{
	if (w->status == PDB_OK)
		w->status = status;
}

static void add_string(struct writer *w, struct rows *r, struct text t)
{
	enum pdb_status status = pdb_string_write(&r->data, t.s, t.len);

	if (status != PDB_OK)
		fail(w, status);
}

// The number of a name in its table; 0 for no name.
static uint32_t number(struct writer *w, uint32_t type, struct text t, uint32_t artist)
{
	struct numbers *n = &w->numbers[type];

	if (w->status != PDB_OK || text_blank(t))
		return 0;
	if (n->count == n->room && !grow_numbers(n)) {
		fail(w, PDB_ERR_MEMORY);
		return 0;
	}

	size_t at = slot_of(n, t, artist);
	if (!n->slots[at]) {
		n->list[n->count++] = (struct numbered){ t, artist };
		n->slots[at] = (uint32_t)n->count;
	}
	return n->slots[at];
}

//
// Tracks
//

// Texts that open a file on the player are never shortened.
static bool is_path(size_t i)
{
	return i == 14 || i == 19 || i == 20;
}

// Shortens the longest text, the last one of equals. Returns false when nothing is left.
static bool shorten(struct text *texts)
{
	size_t longest = 0;
	size_t most = 0;

	// Text 0 is the ISRC, which has a length of its own.
	for (size_t i = 1; i < TRACK_TEXTS; i++) {
		size_t n = text_chars(texts[i]);

		if (!is_path(i) && n >= most) {
			longest = i;
			most = n;
		}
	}
	if (most == 0)
		return false;
	texts[longest] = text_clip(texts[longest], most / 2);
	return true;
}

static void add_track_row(struct writer *w, const uint8_t *head, struct text *texts)
{
	struct rows *r = &w->rows[PDB_TRACKS];
	size_t start = r->data.len;
	struct buf encoded = { 0 };

	for (size_t i = 1; i < TRACK_TEXTS; i++)
		texts[i] = text_clip(texts[i], PDB_MAX_STRING_CHARS);
	for (;;) {
		struct pdb_bytes strings[TRACK_TEXTS];
		size_t ends[TRACK_TEXTS];
		size_t from = 0;

		encoded.len = 0;
		r->data.len = start;
		pdb_isrc_write(&encoded, texts[0].s, texts[0].len);
		ends[0] = encoded.len;
		for (size_t i = 1; i < TRACK_TEXTS; i++) {
			enum pdb_status status = pdb_string_write(&encoded, texts[i].s, texts[i].len);

			if (status != PDB_OK)
				fail(w, status);
			ends[i] = encoded.len;
		}
		if (w->status != PDB_OK || encoded.failed)
			break;
		for (size_t i = 0; i < TRACK_TEXTS; i++) {
			strings[i] = (struct pdb_bytes){ encoded.data + from, ends[i] - from };
			from = ends[i];
		}

		enum pdb_status status = pdb_row_write(&r->data, head, TRACK_HEAD, strings, TRACK_TEXTS, true);
		if (status != PDB_OK) {
			fail(w, status);
			break;
		}
		if (r->data.len - start <= PDB_MAX_ROW || !shorten(texts))
			break;
	}
	if (encoded.failed)
		fail(w, PDB_ERR_MEMORY);
	buf_free(&encoded);
	end_row(r);
}

static void add_track(struct writer *w, const struct lib_track *t)
{
	uint8_t h[TRACK_HEAD] = { 0x24 };
	const uint32_t artist = number(w, PDB_ARTISTS, t->artist, 0);
	const uint32_t composer = number(w, PDB_ARTISTS, t->composer, 0);
	const uint32_t original = number(w, PDB_ARTISTS, t->original_artist, 0);
	const uint32_t remixer = number(w, PDB_ARTISTS, t->remixer, 0);
	const uint32_t album_artist = text_blank(t->album_artist) ? artist : number(w, PDB_ARTISTS, t->album_artist, 0);

	put_le32(h + 0x04, 0x000c0700);
	put_le32(h + 0x08, t->sample_rate);
	put_le32(h + 0x0c, composer);
	put_le32(h + 0x10, t->file_size);
	// Looks random in real exports; here it stays the same for the same file.
	put_le32(h + 0x14, text_hash(t->file_path));
	put_le16(h + 0x18, 0xfa80);
	put_le16(h + 0x1a, 0x05e7);
	if (t->from_drive) {
		memcpy(h + 0x04, t->drive_head + 0x04, 4);
		memcpy(h + 0x14, t->drive_head + 0x14, 8);
	}
	put_le32(h + 0x1c, number(w, PDB_ARTWORK, t->artwork_path, 0));
	put_le32(h + 0x20, number(w, PDB_KEYS, t->key, 0));
	put_le32(h + 0x24, original);
	put_le32(h + 0x28, number(w, PDB_LABELS, t->label, 0));
	put_le32(h + 0x2c, remixer);
	put_le32(h + 0x30, t->bitrate);
	put_le32(h + 0x34, t->track_no);
	put_le32(h + 0x38, t->bpm100);
	put_le32(h + 0x3c, number(w, PDB_GENRES, t->genre, 0));
	put_le32(h + 0x40, number(w, PDB_ALBUMS, t->album, album_artist));
	put_le32(h + 0x44, artist);
	put_le32(h + 0x48, t->id);
	put_le16(h + 0x4c, t->disc_no);
	put_le16(h + 0x4e, t->play_count);
	put_le16(h + 0x50, t->year);
	put_le16(h + 0x52, t->sample_depth);
	put_le16(h + 0x54, t->duration);
	put_le16(h + 0x56, t->from_drive ? get_le16(t->drive_head + 0x56) : 0x29);
	h[0x58] = t->color;
	h[0x59] = t->rating;
	put_le16(h + 0x5a, t->file_type);

	// Texts that are not understood start as in the newest real exports: 2 and 3 are counters,
	// 6 is "publish track information".
	struct text texts[TRACK_TEXTS] = { [2] = TEXT("1"), [3] = TEXT("1"), [6] = TEXT("ON") };
	if (t->from_drive)
		memcpy(texts, t->drive_texts, sizeof(texts));
	texts[1] = t->lyricist;
	texts[5] = t->message;
	texts[7] = t->autoload ? TEXT("ON") : TEXT("");
	texts[10] = t->date_added;
	texts[11] = t->release_date;
	texts[12] = t->mix_name;
	texts[14] = t->analyze_path;
	texts[15] = t->analyze_date;
	texts[16] = t->comment;
	texts[17] = t->title;
	texts[19] = text_file_name(t->file_path);
	texts[20] = t->file_path;
	add_track_row(w, h, texts);
}

static int by_id(const void *a, const void *b)
{
	const struct lib_track *x = *(const struct lib_track *const *)a;
	const struct lib_track *y = *(const struct lib_track *const *)b;

	return (x->id > y->id) - (x->id < y->id);
}

static void add_tracks(struct writer *w)
{
	size_t n = w->lib->track_count;
	const struct lib_track **order = calloc(n + 1, sizeof(*order));

	if (!order) {
		fail(w, PDB_ERR_MEMORY);
		return;
	}
	for (size_t i = 0; i < n; i++)
		order[i] = &w->lib->tracks[i];
	qsort(order, n, sizeof(*order), by_id);
	for (size_t i = 0; i < n && w->status == PDB_OK; i++)
		add_track(w, order[i]);
	free(order);
}

//
// Names
//

// Artists and albums: a fixed part, one 8-bit offset and the name.
static void add_name_row(struct writer *w, struct rows *r, const uint8_t *fixed, size_t len, struct text t)
{
	struct buf s = { 0 };
	enum pdb_status status = pdb_string_write(&s, t.s, t.len);

	if (status == PDB_OK) {
		struct pdb_bytes string = { s.data, s.len };

		status = pdb_row_write(&r->data, fixed, len, &string, 1, false);
	}
	if (status != PDB_OK)
		fail(w, status);
	buf_free(&s);
	end_row(r);
}

static void add_names(struct writer *w, uint32_t type)
{
	const struct numbers *n = &w->numbers[type];
	struct rows *r = &w->rows[type];

	for (uint32_t i = 0; i < n->count; i++) {
		uint8_t fixed[20] = { 0 };

		switch (type) {
		case PDB_ARTISTS:
			fixed[0] = 0x60;
			put_le32(fixed + 4, i + 1);
			add_name_row(w, r, fixed, 8, n->list[i].text);
			break;
		case PDB_ALBUMS:
			fixed[0] = 0x80;
			put_le32(fixed + 8, n->list[i].artist);
			put_le32(fixed + 12, i + 1);
			add_name_row(w, r, fixed, 20, n->list[i].text);
			break;
		default:
			add_u32(r, i + 1);
			if (type == PDB_KEYS)
				add_u32(r, i + 1);
			add_string(w, r, n->list[i].text);
			end_row(r);
			break;
		}
	}
}

static void add_colors(struct writer *w)
{
	struct rows *r = &w->rows[PDB_COLORS];

	for (uint8_t i = 0; i < TRACK_COLORS; i++) {
		const uint8_t fixed[8] = { 0, 0, 0, 0, (uint8_t)(i + 1), (uint8_t)(i + 1), 0, 0 };

		buf_add(&r->data, fixed, sizeof(fixed));
		add_string(w, r, w->lib->has_color_names ? w->lib->color_names[i] : default_colors[i]);
		end_row(r);
	}
}

//
// Playlists and histories
//

static void add_playlists(struct writer *w)
{
	struct rows *tree = &w->rows[PDB_PLAYLIST_TREE];
	struct rows *entries = &w->rows[PDB_PLAYLIST_ENTRIES];

	for (size_t i = 0; i < w->lib->node_count; i++) {
		const struct lib_node *n = &w->lib->nodes[i];

		add_u32(tree, n->parent);
		add_u32(tree, 0);
		add_u32(tree, n->seq);
		add_u32(tree, n->id);
		add_u32(tree, n->folder);
		add_string(w, tree, n->name);
		end_row(tree);
		for (size_t k = 0; k < n->entry_count; k++) {
			add_u32(entries, (uint32_t)k + 1);
			add_u32(entries, n->entries[k]);
			add_u32(entries, n->id);
			end_row(entries);
		}
	}
}

static void add_histories(struct writer *w)
{
	struct rows *lists = &w->rows[PDB_HISTORY_PLAYLISTS];
	struct rows *entries = &w->rows[PDB_HISTORY_ENTRIES];

	for (size_t i = 0; i < w->lib->history_count; i++) {
		const struct lib_history *h = &w->lib->histories[i];

		add_u32(lists, h->id);
		add_string(w, lists, h->name);
		end_row(lists);
		for (size_t k = 0; k < h->entry_count; k++) {
			add_u32(entries, h->entries[k]);
			add_u32(entries, h->id);
			add_u32(entries, (uint32_t)k + 1);
			end_row(entries);
		}
	}
}

//
// Browse menus
//

static void add_columns(struct writer *w)
{
	struct rows *r = &w->rows[PDB_COLUMNS];

	for (size_t i = 0; i < COUNT(columns); i++) {
		struct buf name = { 0 };

		buf_add_codepoint(&name, 0xfffa);
		buf_add(&name, columns[i].name, strlen(columns[i].name));
		buf_add_codepoint(&name, 0xfffb);
		if (name.failed)
			fail(w, PDB_ERR_MEMORY);
		add_u16(r, columns[i].id);
		add_u16(r, columns[i].kind);
		add_string(w, r, (struct text){ (const char *)name.data, name.len });
		end_row(r);
		buf_free(&name);
	}
}

static bool contains(const uint16_t *list, size_t count, uint16_t id)
{
	for (size_t i = 0; i < count; i++) {
		if (list[i] == id)
			return true;
	}
	return false;
}

static bool has_row(const uint8_t rows[][MENU_ROW], size_t count, uint16_t id)
{
	for (size_t i = 0; i < count; i++) {
		if (get_le16(rows[i]) == id)
			return true;
	}
	return false;
}

// Position of `id`, from 1, among the ids of `list` that have a row and are not in `without`.
// 0 when it is not there; `count` receives how many there are.
static size_t position(const uint16_t *list, size_t len, const uint8_t rows[][MENU_ROW], size_t row_count, const uint16_t *without, size_t without_count, uint16_t id,
		       size_t *count)
{
	size_t found = 0;
	size_t n = 0;
	uint16_t last = 0;

	for (size_t i = 0; i < len; i++) {
		if (!has_row(rows, row_count, list[i]) || contains(without, without_count, list[i]) || (n && list[i] == last))
			continue;
		last = list[i];
		n++;
		if (last == id && !found)
			found = n;
	}
	*count = n;
	return found;
}

// The chosen categories, then the fixed ones that were not chosen.
static size_t category_position(const struct lib_browse *b, uint16_t id)
{
	size_t count;
	size_t at = position(b->categories, b->category_count, menu, COUNT(menu), NULL, 0, id, &count);

	for (size_t i = 0; i < COUNT(fixed_categories) && !at; i++) {
		if (contains(b->categories, b->category_count, fixed_categories[i]))
			continue;
		count++;
		if (fixed_categories[i] == id)
			at = count;
	}
	return at;
}

// The fixed sort options, then the chosen ones.
static size_t sort_position(const struct lib_browse *b, uint16_t id)
{
	size_t count;

	for (size_t i = 0; i < COUNT(fixed_sorts); i++) {
		if (fixed_sorts[i] == id)
			return i + 1;
	}

	size_t at = position(b->sorts, b->sort_count, sorts, COUNT(sorts), fixed_sorts, COUNT(fixed_sorts), id, &count);
	return at ? at + COUNT(fixed_sorts) : 0;
}

static void add_menus(struct writer *w)
{
	const struct library *lib = w->lib;

	for (size_t i = 0; i < COUNT(menu); i++) {
		struct rows *r = &w->rows[PDB_MENU];
		uint8_t row[MENU_ROW];

		memcpy(row, menu[i], sizeof(row));
		if (lib->has_browse) {
			size_t at = category_position(&lib->browse, get_le16(row));

			// A visible row keeps the visibility it had in the original.
			if (!at)
				row[5] = 1;
			else if (row[5] == 1)
				row[5] = 0;
			put_le16(row + 6, (uint16_t)at);
		}
		buf_add(&r->data, row, sizeof(row));
		end_row(r);
	}
	for (size_t i = 0; i < COUNT(sorts); i++) {
		struct rows *r = &w->rows[PDB_SORTS];
		uint8_t row[MENU_ROW];

		memcpy(row, sorts[i], sizeof(row));
		if (lib->has_browse) {
			size_t at = sort_position(&lib->browse, get_le16(row));

			row[4] = !at;
			row[5] = (uint8_t)at;
		}
		buf_add(&r->data, row, sizeof(row));
		end_row(r);
	}
}

//
// Synchronisation history: every export marks the earlier rows deleted and adds one
//

// The row, at place `index` of its page. rekordbox gives it 40 bytes, more for a long name.
static void history_row(struct writer *w, struct buf *out, size_t index)
{
	struct rows r = { 0 };

	add_u16(&r, 0x0280);
	add_u16(&r, (uint16_t)(index * 0x20));
	add_u32(&r, (uint32_t)w->lib->track_count);
	add_u32(&r, 0);
	add_string(w, &r, w->date);
	add_u16(&r, 0x1e19);
	add_string(w, &r, TEXT("1000"));
	add_string(w, &r, text_clip(w->lib->device_name, 63));

	size_t len = (r.data.len + 7) & ~(size_t)7;
	buf_add_zeros(&r.data, (len > 40 ? len : 40) - r.data.len);
	*out = r.data;
	if (out->failed)
		fail(w, PDB_ERR_MEMORY);
}

static void add_history_page(struct writer *w)
{
	const struct buf *kept = &w->lib->pages[PDB_HISTORY];
	size_t pages = kept->len / PDB_PAGE;
	struct buf row;
	size_t index = 0;
	bool added = false;

	buf_add(&w->history, kept->data, pages * PDB_PAGE);
	if (w->history.failed) {
		fail(w, PDB_ERR_MEMORY);
		return;
	}
	if (pages)
		index = pdb_page_rows(w->history.data + (pages - 1) * PDB_PAGE);
	for (size_t i = 0; i + 1 < pages; i++)
		pdb_page_retire(w->history.data + i * PDB_PAGE);

	if (pages) {
		history_row(w, &row, index);
		if (w->status == PDB_OK)
			added = pdb_page_replace(w->history.data + (pages - 1) * PDB_PAGE, row.data, row.len);
		buf_free(&row);
	}
	if (!added && w->status == PDB_OK) {
		if (pages)
			pdb_page_retire(w->history.data + (pages - 1) * PDB_PAGE);
		buf_add_zeros(&w->history, PDB_PAGE);
		history_row(w, &row, 0);
		if (w->status == PDB_OK && !w->history.failed) {
			uint8_t *pg = w->history.data + pages * PDB_PAGE;

			pdb_page_init(pg, PDB_HISTORY);
			pdb_page_replace(pg, row.data, row.len);
		}
		buf_free(&row);
	}
	if (w->history.failed)
		fail(w, PDB_ERR_MEMORY);
}

enum pdb_status library_write(struct buf *out, const struct library *lib, struct text date)
{
	static const uint32_t names[] = { PDB_GENRES, PDB_ARTISTS, PDB_ALBUMS, PDB_LABELS, PDB_KEYS, PDB_ARTWORK };
	struct writer w = { .lib = lib, .date = date };
	struct pdb_table tables[PDB_HISTORY + 1] = { 0 };

	if (lib->failed)
		return PDB_ERR_MEMORY;

	add_tracks(&w);
	for (size_t i = 0; i < COUNT(names); i++)
		add_names(&w, names[i]);
	add_colors(&w);
	add_playlists(&w);
	add_histories(&w);
	add_columns(&w);
	add_menus(&w);
	add_history_page(&w);

	for (uint32_t i = 0; i <= PDB_HISTORY; i++) {
		const struct buf *pages = i == PDB_HISTORY ? &w.history : &lib->pages[i];

		if (!finish_rows(&w.rows[i]))
			fail(&w, PDB_ERR_MEMORY);
		tables[i] = (struct pdb_table){
			.type = i,
			.rows = w.rows[i].list,
			.row_count = w.rows[i].count,
			.raw_pages = pages->data,
			.raw_page_count = pages->len / PDB_PAGE,
			.index_entries = i == PDB_TRACKS,
			.index_shift = i == PDB_TRACKS || i == PDB_ARTISTS || i == PDB_ALBUMS,
		};
	}
	if (w.status == PDB_OK)
		w.status = pdb_write(out, tables, COUNT(tables), HEADER_UNKNOWN, HEADER_SEQUENCE);

	for (size_t i = 0; i <= PDB_HISTORY; i++)
		free_rows(&w.rows[i]);
	for (size_t i = 0; i <= PDB_ARTWORK; i++)
		free_numbers(&w.numbers[i]);
	buf_free(&w.history);
	return w.status;
}
