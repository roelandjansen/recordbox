#include "library.h"

#include <stdlib.h>
#include <string.h>

// A name from one of the tables tracks refer to.
struct name {
	uint32_t id;
	uint32_t artist;		// albums only
	size_t order;
	struct text text;
};

// The names of one table, sorted by id and each id once.
struct names {
	struct name *list;
	size_t count;
};

// An entry of a playlist or a history.
struct entry {
	uint32_t list;
	uint32_t seq;
	uint32_t track;
};

struct reader {
	struct library *lib;
	struct pdb db;
	struct buf scratch;
	struct names names[PDB_ARTWORK + 1];
	enum pdb_status status;
};

// ---------------------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------------------

static struct text keep_scratch(struct reader *r)
{
	if (r->scratch.failed)
		r->lib->failed = true;
	return library_text(r->lib, r->scratch.data, r->scratch.len);
}

static struct text string_at(struct reader *r, const struct pdb_iter *it, size_t pos)
{
	r->scratch.len = 0;
	pdb_string_read(&r->scratch, it->row, it->len, pos);
	return keep_scratch(r);
}

static struct text string_of(struct reader *r, const struct pdb_iter *it, size_t table_at, size_t index, bool wide)
{
	r->scratch.len = 0;
	pdb_row_string(&r->scratch, it->row, it->len, table_at, index, wide);
	return keep_scratch(r);
}

static uint32_t field(const struct pdb_iter *it, size_t at)
{
	return pdb_u32(it->row, it->len, at);
}

static uint16_t field16(const struct pdb_iter *it, size_t at)
{
	return pdb_u16(it->row, it->len, at);
}

// Next row of a walk; also ends the walk when something went wrong.
static bool next(struct reader *r, struct pdb_iter *it)
{
	if (r->status != PDB_OK)
		return false;
	if (r->lib->failed) {
		r->status = PDB_ERR_MEMORY;
		return false;
	}
	if (pdb_next(it))
		return true;
	r->status = it->status;
	return false;
}

static size_t count_rows(const struct reader *r, uint32_t type)
{
	struct pdb_iter it;
	size_t n = 0;

	pdb_rows(&it, &r->db, type);
	while (pdb_next(&it))
		n++;
	return n;
}

// An array for every row of a table, with its number of rows.
static void *row_array(struct reader *r, uint32_t type, size_t size)
{
	void *p = r->status == PDB_OK ? calloc(count_rows(r, type) + 1, size) : NULL;

	if (!p && r->status == PDB_OK)
		r->status = PDB_ERR_MEMORY;
	return p;
}

// ---------------------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------------------

static int by_id(const void *a, const void *b)
{
	const struct name *x = a;
	const struct name *y = b;

	if (x->id != y->id)
		return x->id < y->id ? -1 : 1;
	return (x->order > y->order) - (x->order < y->order);
}

static void read_names(struct reader *r, uint32_t type)
{
	struct names *names = &r->names[type];
	struct pdb_iter it;
	size_t n = 0;

	names->list = row_array(r, type, sizeof(*names->list));
	pdb_rows(&it, &r->db, type);
	while (next(r, &it)) {
		struct name *name = &names->list[n];
		// Bit 2 of the row's kind: 16-bit string offsets.
		bool wide = field16(&it, 0) & 4;

		name->order = n++;
		switch (type) {
		case PDB_ARTISTS:
			name->id = field(&it, 4);
			name->text = string_of(r, &it, 8, 0, wide);
			break;
		case PDB_ALBUMS:
			name->artist = field(&it, 8);
			name->id = field(&it, 12);
			name->text = string_of(r, &it, 20, 0, wide);
			break;
		case PDB_KEYS:
			name->id = field(&it, 0);
			name->text = string_at(r, &it, 8);
			break;
		default:
			name->id = field(&it, 0);
			name->text = string_at(r, &it, 4);
			break;
		}
	}
	if (r->status != PDB_OK || n == 0)
		return;

	// The last row of an id counts.
	qsort(names->list, n, sizeof(*names->list), by_id);
	for (size_t i = 0; i < n; i++) {
		if (i + 1 == n || names->list[i].id != names->list[i + 1].id)
			names->list[names->count++] = names->list[i];
	}
}

static const struct name *find_name(const struct reader *r, uint32_t type, uint32_t id)
{
	struct name key = { .id = id };
	const struct names *names = &r->names[type];
	size_t from = 0;
	size_t to = names->count;

	while (from < to) {
		size_t mid = from + (to - from) / 2;

		if (names->list[mid].id < key.id)
			from = mid + 1;
		else
			to = mid;
	}
	return from < names->count && names->list[from].id == id ? &names->list[from] : NULL;
}

static struct text name_of(const struct reader *r, uint32_t type, uint32_t id)
{
	const struct name *name = id ? find_name(r, type, id) : NULL;

	return name ? name->text : (struct text){ 0 };
}

// ---------------------------------------------------------------------------------------
// Tracks
// ---------------------------------------------------------------------------------------

static void read_track(struct reader *r, const struct pdb_iter *it)
{
	struct lib_track *t = library_add_track(r->lib);
	struct text *texts;

	if (!t)
		return;
	t->from_drive = true;
	memcpy(t->drive_head, it->row, TRACK_HEAD);
	texts = t->drive_texts;
	for (size_t i = 0; i < TRACK_TEXTS; i++)
		texts[i] = string_of(r, it, TRACK_HEAD, i, field16(it, 0) & 4);

	t->sample_rate = field(it, 0x08);
	t->composer = name_of(r, PDB_ARTISTS, field(it, 0x0c));
	t->file_size = field(it, 0x10);
	t->artwork_path = name_of(r, PDB_ARTWORK, field(it, 0x1c));
	t->key = name_of(r, PDB_KEYS, field(it, 0x20));
	t->original_artist = name_of(r, PDB_ARTISTS, field(it, 0x24));
	t->label = name_of(r, PDB_LABELS, field(it, 0x28));
	t->remixer = name_of(r, PDB_ARTISTS, field(it, 0x2c));
	t->bitrate = field(it, 0x30);
	t->track_no = field(it, 0x34);
	t->bpm100 = field(it, 0x38);
	t->genre = name_of(r, PDB_GENRES, field(it, 0x3c));

	const struct name *album = find_name(r, PDB_ALBUMS, field(it, 0x40));
	t->album = name_of(r, PDB_ALBUMS, field(it, 0x40));
	if (album)
		t->album_artist = name_of(r, PDB_ARTISTS, album->artist);

	t->artist = name_of(r, PDB_ARTISTS, field(it, 0x44));
	t->id = field(it, 0x48);
	t->disc_no = field16(it, 0x4c);
	t->play_count = field16(it, 0x4e);
	t->year = field16(it, 0x50);
	t->sample_depth = field16(it, 0x52);
	t->duration = field16(it, 0x54);
	t->color = it->row[0x58];
	t->rating = it->row[0x59];
	t->file_type = field16(it, 0x5a);

	t->lyricist = texts[1];
	t->message = texts[5];
	t->autoload = text_equal(texts[7], TEXT("ON"));
	t->date_added = texts[10];
	t->release_date = texts[11];
	t->mix_name = texts[12];
	t->analyze_path = texts[14];
	t->analyze_date = texts[15];
	t->comment = texts[16];
	t->title = texts[17];
	t->file_path = texts[20];
}

// Tracks by id; rows of one id in the order they were read.
struct track_ref {
	uint32_t id;
	size_t index;
};

static int by_track(const void *a, const void *b)
{
	const struct track_ref *x = a;
	const struct track_ref *y = b;

	if (x->id != y->id)
		return x->id < y->id ? -1 : 1;
	return (x->index > y->index) - (x->index < y->index);
}

static void sort_tracks(struct reader *r)
{
	struct library *lib = r->lib;
	size_t n = lib->track_count;
	size_t kept = 0;

	if (r->status != PDB_OK || n == 0)
		return;

	struct track_ref *refs = calloc(n, sizeof(*refs));
	struct lib_track *sorted = refs ? calloc(n, sizeof(*sorted)) : NULL;
	if (!sorted) {
		free(refs);
		r->status = PDB_ERR_MEMORY;
		return;
	}
	for (size_t i = 0; i < n; i++)
		refs[i] = (struct track_ref){ lib->tracks[i].id, i };
	qsort(refs, n, sizeof(*refs), by_track);
	// The last row of an id counts.
	for (size_t i = 0; i < n; i++) {
		if (i + 1 == n || refs[i].id != refs[i + 1].id)
			sorted[kept++] = lib->tracks[refs[i].index];
	}
	// The list has room for more than it needs now, which library_add_track() can live with.
	memcpy(lib->tracks, sorted, kept * sizeof(*sorted));
	lib->track_count = kept;
	free(sorted);
	free(refs);
}

static void read_tracks(struct reader *r)
{
	struct pdb_iter it;

	pdb_rows(&it, &r->db, PDB_TRACKS);
	while (next(r, &it)) {
		// The fixed part and the start of the offsets.
		if (it.len >= TRACK_HEAD + 2)
			read_track(r, &it);
	}
	sort_tracks(r);
}

// ---------------------------------------------------------------------------------------
// Playlists and histories
// ---------------------------------------------------------------------------------------

static int by_position(const void *a, const void *b)
{
	const struct entry *x = a;
	const struct entry *y = b;

	if (x->list != y->list)
		return x->list < y->list ? -1 : 1;
	if (x->seq != y->seq)
		return x->seq < y->seq ? -1 : 1;
	return (x->track > y->track) - (x->track < y->track);
}

// The entries of all lists of a table, sorted by list and position.
static struct entry *read_entries(struct reader *r, uint32_t type, size_t *count)
{
	struct entry *list = row_array(r, type, sizeof(*list));
	bool history = type == PDB_HISTORY_ENTRIES;
	struct pdb_iter it;

	*count = 0;
	pdb_rows(&it, &r->db, type);
	while (next(r, &it)) {
		struct entry *e = &list[(*count)++];

		e->seq = field(&it, history ? 8 : 0);
		e->track = field(&it, history ? 0 : 4);
		e->list = field(&it, history ? 4 : 8);
	}
	if (r->status != PDB_OK) {
		free(list);
		return NULL;
	}
	if (*count)
		qsort(list, *count, sizeof(*list), by_position);
	return list;
}

// Hands the entries of list `id` over; a second list with that id gets none.
static uint32_t *take_entries(struct reader *r, struct entry *list, size_t count, uint32_t id, bool only_known, size_t *taken)
{
	size_t from = 0;
	size_t to = count;
	size_t n = 0;

	*taken = 0;
	while (from < to) {
		size_t mid = from + (to - from) / 2;

		if (list[mid].list < id)
			from = mid + 1;
		else
			to = mid;
	}
	while (from + n < count && list[from + n].list == id)
		n++;

	uint32_t *ids = library_ids(r->lib, n);
	if (!ids)
		return NULL;
	for (size_t i = from; i < from + n; i++) {
		if (!only_known || library_find_track(r->lib, list[i].track))
			ids[(*taken)++] = list[i].track;
	}
	return ids;
}

struct list_ref {
	uint32_t id;
	size_t index;
};

static int by_list(const void *a, const void *b)
{
	const struct list_ref *x = a;
	const struct list_ref *y = b;

	if (x->id != y->id)
		return x->id < y->id ? -1 : 1;
	return (x->index > y->index) - (x->index < y->index);
}

static void read_playlists(struct reader *r)
{
	struct library *lib = r->lib;
	struct pdb_iter it;
	size_t count;

	pdb_rows(&it, &r->db, PDB_PLAYLIST_TREE);
	while (next(r, &it)) {
		struct lib_node *n = library_add_node(lib);

		if (!n)
			continue;
		n->parent = field(&it, 0);
		n->seq = field(&it, 8);
		n->id = field(&it, 12);
		n->folder = field(&it, 16) != 0;
		n->name = string_at(r, &it, 20);
	}

	struct list_ref *refs = row_array(r, PDB_PLAYLIST_TREE, sizeof(*refs));
	struct entry *entries = read_entries(r, PDB_PLAYLIST_ENTRIES, &count);
	if (entries) {
		for (size_t i = 0; i < lib->node_count; i++)
			refs[i] = (struct list_ref){ lib->nodes[i].id, i };
		qsort(refs, lib->node_count, sizeof(*refs), by_list);
		for (size_t i = 0; i < lib->node_count; i++) {
			struct lib_node *n = &lib->nodes[refs[i].index];

			if (i == 0 || refs[i].id != refs[i - 1].id)
				n->entries = take_entries(r, entries, count, n->id, true, &n->entry_count);
		}
	}
	free(entries);
	free(refs);
}

static void read_histories(struct reader *r)
{
	struct library *lib = r->lib;
	struct pdb_iter it;
	size_t count;

	pdb_rows(&it, &r->db, PDB_HISTORY_PLAYLISTS);
	while (next(r, &it)) {
		struct lib_history *h = library_add_history(lib);

		if (!h)
			continue;
		h->id = field(&it, 0);
		h->name = string_at(r, &it, 4);
	}

	struct list_ref *refs = row_array(r, PDB_HISTORY_PLAYLISTS, sizeof(*refs));
	struct entry *entries = read_entries(r, PDB_HISTORY_ENTRIES, &count);
	if (entries) {
		for (size_t i = 0; i < lib->history_count; i++)
			refs[i] = (struct list_ref){ lib->histories[i].id, i };
		qsort(refs, lib->history_count, sizeof(*refs), by_list);
		for (size_t i = 0; i < lib->history_count; i++) {
			struct lib_history *h = &lib->histories[refs[i].index];

			if (i == 0 || refs[i].id != refs[i - 1].id)
				h->entries = take_entries(r, entries, count, h->id, false, &h->entry_count);
		}
	}
	free(entries);
	free(refs);
}

// ---------------------------------------------------------------------------------------
// Settings of the drive
// ---------------------------------------------------------------------------------------

// The colour table counts when it names each of the eight colours once.
static void read_colors(struct reader *r)
{
	struct library *lib = r->lib;
	struct pdb_iter it;
	unsigned seen = 0;
	size_t rows = 0;

	pdb_rows(&it, &r->db, PDB_COLORS);
	while (next(r, &it)) {
		if (it.len <= 8)
			continue;
		uint8_t id = it.row[5];

		rows++;
		if (id < 1 || id > TRACK_COLORS)
			continue;
		seen |= 1u << (id - 1);
		lib->color_names[id - 1] = string_at(r, &it, 8);
	}
	lib->has_color_names = rows == TRACK_COLORS && seen == (1u << TRACK_COLORS) - 1;
}

// Bytes the string at `pos` takes.
static size_t string_size(const struct pdb_iter *it, size_t pos)
{
	if (pos >= it->len)
		return 0;
	return it->row[pos] & 1 ? it->row[pos] >> 1 : field16(it, pos + 1);
}

// The newest row of the synchronisation history: date, 0x1e19, version, device name.
static void read_device_name(struct reader *r)
{
	struct pdb_iter it;

	pdb_rows(&it, &r->db, PDB_HISTORY);
	while (next(r, &it)) {
		size_t version = 12 + string_size(&it, 12) + 2;

		r->lib->device_name = string_at(r, &it, version + string_size(&it, version));
	}
}

struct choice {
	uint16_t place;
	uint16_t column;
};

static int by_choice(const void *a, const void *b)
{
	const struct choice *x = a;
	const struct choice *y = b;

	if (x->place != y->place)
		return x->place < y->place ? -1 : 1;
	return (x->column > y->column) - (x->column < y->column);
}

// The columns of a menu that are shown, in order.
static const uint16_t *read_menu(struct reader *r, uint32_t type, size_t *count)
{
	struct choice *list = row_array(r, type, sizeof(*list));
	struct pdb_iter it;
	size_t n = 0;

	pdb_rows(&it, &r->db, type);
	while (next(r, &it)) {
		if (it.len < 8)
			continue;
		if (type == PDB_MENU && it.row[5] != 1)
			list[n++] = (struct choice){ field16(&it, 6), field16(&it, 0) };
		else if (type == PDB_SORTS && it.row[4] != 1)
			list[n++] = (struct choice){ it.row[5], field16(&it, 0) };
	}
	if (n)
		qsort(list, n, sizeof(*list), by_choice);

	uint16_t *columns = (uint16_t *)(void *)library_ids(r->lib, n);
	for (size_t i = 0; columns && i < n; i++)
		columns[i] = list[i].column;
	free(list);
	*count = columns ? n : 0;
	return columns;
}

static void read_browse(struct reader *r)
{
	struct lib_browse *b = &r->lib->browse;

	b->categories = read_menu(r, PDB_MENU, &b->category_count);
	b->sorts = read_menu(r, PDB_SORTS, &b->sort_count);
	r->lib->has_browse = b->category_count || b->sort_count;
}

static void read_pages(struct reader *r)
{
	static const uint32_t kept[] = LIBRARY_KEPT_TABLES;

	for (size_t i = 0; i < sizeof(kept) / sizeof(*kept) && r->status == PDB_OK; i++) {
		r->status = pdb_data_pages(&r->lib->pages[kept[i]], &r->db, kept[i]);
	}
}

enum pdb_status library_read(struct library *lib, const uint8_t *data, size_t len)
{
	static const uint32_t names[] = { PDB_ARTISTS, PDB_ALBUMS, PDB_GENRES, PDB_LABELS, PDB_KEYS, PDB_ARTWORK };
	struct reader r = { .lib = lib };
	uint32_t page;

	r.status = pdb_open(&r.db, data, len);
	if (r.status == PDB_OK && r.db.page_size != PDB_PAGE)
		r.status = PDB_ERR_HEADER;
	if (r.status == PDB_OK)
		r.status = pdb_check(&r.db, &page);

	for (size_t i = 0; i < sizeof(names) / sizeof(*names) && r.status == PDB_OK; i++)
		read_names(&r, names[i]);
	read_tracks(&r);
	read_playlists(&r);
	read_histories(&r);
	read_colors(&r);
	read_browse(&r);
	read_device_name(&r);
	read_pages(&r);

	for (size_t i = 0; i <= PDB_ARTWORK; i++)
		free(r.names[i].list);
	buf_free(&r.scratch);
	return r.status == PDB_OK && lib->failed ? PDB_ERR_MEMORY : r.status;
}
