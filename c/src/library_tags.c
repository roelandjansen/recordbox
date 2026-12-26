#include "library.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "rows.h"

#define TAGS 3
#define TRACK_TAGS 4
#define UNKNOWN 7

// Values every export of a new library carries in its header.
#define HEADER_UNKNOWN 5
#define HEADER_SEQUENCE 6

#define TAG_HEAD 0x1c

// The offsets of the two strings have 8 bits: the name must end before byte 255 of the row.
#define MAX_TAG_CHARS 100

// ---------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------

struct link {
	uint32_t track;
	uint32_t tag;
	size_t order;
};

static int by_track(const void *a, const void *b)
{
	const struct link *x = a;
	const struct link *y = b;

	if (x->track != y->track)
		return x->track < y->track ? -1 : 1;
	return (x->order > y->order) - (x->order < y->order);
}

static enum pdb_status read_tags(struct library *lib, const struct pdb *db)
{
	struct buf name = { 0 };
	struct pdb_iter it;

	pdb_rows(&it, db, TAGS);
	while (pdb_next(&it)) {
		struct lib_tag *t = library_add_tag(lib);

		if (!t)
			break;
		t->parent = pdb_u32(it.row, it.len, 12);
		t->pos = pdb_u32(it.row, it.len, 16);
		t->id = pdb_u32(it.row, it.len, 20);
		t->category = pdb_u8(it.row, it.len, 27) == 1;
		name.len = 0;
		pdb_row_string(&name, it.row, it.len, TAG_HEAD, 0, pdb_u16(it.row, it.len, 0) & 4);
		t->name = library_text(lib, name.data, name.len);
	}
	if (name.failed)
		lib->failed = true;
	buf_free(&name);
	return lib->failed ? PDB_ERR_MEMORY : it.status;
}

static enum pdb_status read_track_tags(struct library *lib, const struct pdb *db)
{
	struct buf links = { 0 };
	struct pdb_iter it;
	size_t n = 0;

	pdb_rows(&it, db, TRACK_TAGS);
	while (pdb_next(&it)) {
		struct link link = { pdb_u32(it.row, it.len, 4), pdb_u32(it.row, it.len, 8), n++ };

		buf_add(&links, &link, sizeof(link));
	}
	if (links.failed)
		it.status = PDB_ERR_MEMORY;
	if (it.status != PDB_OK || n == 0) {
		buf_free(&links);
		return it.status;
	}

	struct link *list = (struct link *)(void *)links.data;
	qsort(list, n, sizeof(*list), by_track);
	for (size_t i = 0; i < n;) {
		struct lib_track *t = library_find_track(lib, list[i].track);
		size_t end = i + 1;

		while (end < n && list[end].track == list[i].track)
			end++;
		if (t) {
			t->tags = library_ids(lib, end - i);
			t->tag_count = t->tags ? end - i : 0;
			for (size_t k = 0; k < t->tag_count; k++)
				t->tags[k] = list[i + k].tag;
		}
		i = end;
	}
	buf_free(&links);
	return lib->failed ? PDB_ERR_MEMORY : PDB_OK;
}

enum pdb_status library_read_tags(struct library *lib, const uint8_t *data, size_t len)
{
	static const uint32_t kept[] = LIBRARY_KEPT_TAG_TABLES;
	struct pdb db;
	uint32_t page;
	enum pdb_status status = pdb_open(&db, data, len);

	if (status == PDB_OK && db.page_size != PDB_PAGE)
		status = PDB_ERR_HEADER;
	if (status == PDB_OK)
		status = pdb_check(&db, &page);
	for (size_t i = 0; i < sizeof(kept) / sizeof(*kept) && status == PDB_OK; i++)
		status = pdb_data_pages(&lib->tag_pages[kept[i]], &db, kept[i]);
	if (status == PDB_OK)
		status = read_tags(lib, &db);
	if (status == PDB_OK)
		status = read_track_tags(lib, &db);
	return status;
}

// ---------------------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------------------

struct tag_ref {
	uint32_t parent;
	uint32_t pos;
	size_t index;
};

static int by_position(const void *a, const void *b)
{
	const struct tag_ref *x = a;
	const struct tag_ref *y = b;

	if (x->parent != y->parent)
		return x->parent < y->parent ? -1 : 1;
	if (x->pos != y->pos)
		return x->pos < y->pos ? -1 : 1;
	return (x->index > y->index) - (x->index < y->index);
}

static int by_value(const void *a, const void *b)
{
	const uint32_t *x = a;
	const uint32_t *y = b;

	return (*x > *y) - (*x < *y);
}

static enum pdb_status add_tag(struct rows *r, const struct lib_tag *t, uint32_t parent, uint32_t pos)
{
	uint8_t fixed[TAG_HEAD] = { 0x80, 0x06 };
	const struct text name = text_clip(t->name, MAX_TAG_CHARS);
	struct buf s = { 0 };
	enum pdb_status status = pdb_string_write(&s, name.s, name.len);
	const size_t end = s.len;

	put_le32(fixed + 12, parent);
	put_le32(fixed + 16, pos);
	put_le32(fixed + 20, t->id);
	fixed[27] = t->category;
	if (status == PDB_OK)
		status = pdb_string_write(&s, "", 0);
	if (status == PDB_OK) {
		const struct pdb_bytes strings[] = { { s.data, end }, { s.data + end, s.len - end } };

		status = pdb_row_write(&r->data, fixed, sizeof(fixed), strings, 2, false);
	}
	buf_free(&s);
	rows_end(r);
	return status;
}

// Each category followed by its tags, numbered again from 0. `written` receives the ids of the
// tags, sorted.
static enum pdb_status add_tags(struct rows *r, const struct library *lib, uint32_t *written, size_t *written_count)
{
	size_t n = lib->tag_count;
	struct tag_ref *refs = calloc(n + 1, sizeof(*refs));
	size_t categories = 0;
	enum pdb_status status = PDB_OK;

	if (!refs)
		return PDB_ERR_MEMORY;
	for (size_t i = 0; i < n; i++) {
		if (lib->tags[i].category)
			refs[categories++] = (struct tag_ref){ 0, lib->tags[i].pos, i };
	}

	struct tag_ref *tags = refs + categories;
	size_t tag_count = 0;
	for (size_t i = 0; i < n; i++) {
		if (!lib->tags[i].category)
			tags[tag_count++] = (struct tag_ref){ lib->tags[i].parent, lib->tags[i].pos, i };
	}
	qsort(refs, categories, sizeof(*refs), by_position);
	qsort(tags, tag_count, sizeof(*tags), by_position);

	for (size_t c = 0; c < categories && status == PDB_OK; c++) {
		const struct lib_tag *category = &lib->tags[refs[c].index];
		size_t from = 0;
		size_t to = tag_count;

		status = add_tag(r, category, 0, (uint32_t)c);
		while (from < to) {
			size_t mid = from + (to - from) / 2;

			if (tags[mid].parent < category->id)
				from = mid + 1;
			else
				to = mid;
		}
		for (uint32_t pos = 0; from < tag_count && tags[from].parent == category->id && status == PDB_OK; from++) {
			// Two categories with one id: the first one has the tags.
			if (tags[from].index == SIZE_MAX)
				break;
			status = add_tag(r, &lib->tags[tags[from].index], category->id, pos++);
			written[(*written_count)++] = lib->tags[tags[from].index].id;
			tags[from].index = SIZE_MAX;
		}
	}
	qsort(written, *written_count, sizeof(*written), by_value);
	free(refs);
	return status;
}

// By track, in the order of its list. Tags that were not written are left out.
static enum pdb_status add_track_tags(struct rows *r, const struct library *lib, const uint32_t *written, size_t written_count)
{
	struct buf links = { 0 };
	size_t n = 0;

	for (size_t i = 0; i < lib->track_count && written_count; i++) {
		const struct lib_track *t = &lib->tracks[i];

		for (size_t k = 0; k < t->tag_count; k++) {
			struct link link = { t->id, t->tags[k], n };

			if (!bsearch(&link.tag, written, written_count, sizeof(*written), by_value))
				continue;
			buf_add(&links, &link, sizeof(link));
			n++;
		}
	}
	if (links.failed) {
		buf_free(&links);
		return PDB_ERR_MEMORY;
	}

	struct link *list = (struct link *)(void *)links.data;
	if (n)
		qsort(list, n, sizeof(*list), by_track);
	for (size_t i = 0; i < n; i++) {
		rows_u32(r, 0);
		rows_u32(r, list[i].track);
		rows_u32(r, list[i].tag);
		rows_u32(r, 3);
		rows_end(r);
	}
	buf_free(&links);
	return PDB_OK;
}

enum pdb_status library_write_tags(struct buf *out, const struct library *lib)
{
	// One row that every export carries; its meaning is not known.
	static const uint8_t unknown[60] = { 0, 7, [24] = 0x81, 0xfa, 0xe7, 0x05, 0x03, 0x22, 0x23, 0x24, 0x25, 0x26, 3, 3, 3, 3, 3 };
	static const uint32_t kept[] = LIBRARY_KEPT_TAG_TABLES;
	const struct pdb_bytes unknown_row = { unknown, sizeof(unknown) };
	struct pdb_table tables[LIBRARY_TAG_TABLES] = { 0 };
	struct rows tags = { 0 };
	struct rows track_tags = { 0 };
	size_t written_count = 0;

	if (lib->failed)
		return PDB_ERR_MEMORY;

	uint32_t *written = calloc(lib->tag_count + 1, sizeof(*written));
	enum pdb_status status = written ? add_tags(&tags, lib, written, &written_count) : PDB_ERR_MEMORY;
	if (status == PDB_OK)
		status = add_track_tags(&track_tags, lib, written, written_count);
	if (status == PDB_OK && !(rows_finish(&tags) && rows_finish(&track_tags)))
		status = PDB_ERR_MEMORY;

	if (status == PDB_OK) {
		for (uint32_t i = 0; i < LIBRARY_TAG_TABLES; i++)
			tables[i].type = i;
		for (size_t i = 0; i < sizeof(kept) / sizeof(*kept); i++) {
			tables[kept[i]].raw_pages = lib->tag_pages[kept[i]].data;
			tables[kept[i]].raw_page_count = lib->tag_pages[kept[i]].len / PDB_PAGE;
		}
		tables[TAGS].rows = tags.list;
		tables[TAGS].row_count = tags.count;
		tables[TAGS].index_shift = true;
		tables[TRACK_TAGS].rows = track_tags.list;
		tables[TRACK_TAGS].row_count = track_tags.count;
		tables[UNKNOWN].rows = &unknown_row;
		tables[UNKNOWN].row_count = 1;
		status = pdb_write(out, tables, LIBRARY_TAG_TABLES, HEADER_UNKNOWN, HEADER_SEQUENCE);
	}
	rows_free(&tags);
	rows_free(&track_tags);
	free(written);
	return status;
}
