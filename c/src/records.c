#include "records.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "json.h"

void records_free(struct records *r)
{
	free(r->list);
	*r = (struct records){ 0 };
}

static int compare(struct text a, struct text b)
{
	const size_t n = a.len < b.len ? a.len : b.len;
	const int order = n ? memcmp(a.s, b.s, n) : 0;

	return order ? order : (a.len > b.len) - (a.len < b.len);
}

// The place of a key, or where it would be.
static size_t place(const struct records *r, struct text key)
{
	size_t from = 0;
	size_t to = r->count;

	while (from < to) {
		size_t mid = from + (to - from) / 2;

		if (compare(r->list[mid].key, key) < 0)
			from = mid + 1;
		else
			to = mid;
	}
	return from;
}

const struct text *records_find(const struct records *r, struct text key)
{
	size_t at = place(r, key);

	return at < r->count && text_equal(r->list[at].key, key) ? &r->list[at].value : NULL;
}

void records_set(struct records *r, struct library *lib, struct text key, struct text value)
{
	size_t at = place(r, key);

	if (at < r->count && text_equal(r->list[at].key, key)) {
		r->list[at].value = value;
		return;
	}
	if (r->count == r->room) {
		size_t room = r->room ? 2 * r->room : 64;
		struct record *list = realloc(r->list, room * sizeof(*list));

		if (!list) {
			lib->failed = true;
			return;
		}
		r->list = list;
		r->room = room;
	}
	memmove(r->list + at + 1, r->list + at, (r->count - at) * sizeof(*r->list));
	r->list[at] = (struct record){ key, value };
	r->count++;
}

void records_remove(struct records *r, size_t index)
{
	r->count--;
	memmove(r->list + index, r->list + index + 1, (r->count - index) * sizeof(*r->list));
}

// ---------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------

struct reading {
	struct records *r;
	struct library *lib;
	enum record_kind kind;
};

static bool read_record(void *context, struct text name, struct json *in)
{
	const struct reading *to = context;
	struct buf b = { 0 };
	int64_t n = 0;
	bool ok;

	if (to->kind == RECORD_TEXTS) {
		ok = json_text(in, &b);
	} else {
		char s[24];

		ok = json_whole(in, 0, UINT32_MAX, &n);
		buf_add(&b, s, (size_t)snprintf(s, sizeof(s), "%lld", (long long)n));
	}
	if (b.failed)
		to->lib->failed = true;
	else if (ok)
		records_set(to->r, to->lib, library_text(to->lib, name.s, name.len), library_text(to->lib, b.data, b.len));
	buf_free(&b);
	return ok;
}

void records_read(struct records *r, struct library *lib, enum record_kind kind, const uint8_t *data, size_t len)
{
	struct json in = { data, data + len };
	struct reading to = { r, lib, kind };

	if (!len || !json_object(&in, read_record, &to) || !json_end(&in))
		r->count = 0;
}

void records_load(struct records *r, struct library *lib, const struct drive *d, struct text path, enum record_kind kind)
{
	struct buf b = { 0 };

	if (drive_load(d, path, &b))
		records_read(r, lib, kind, b.data, b.len);
	buf_free(&b);
}

// ---------------------------------------------------------------------------------------
// Writing, as the app does it
// ---------------------------------------------------------------------------------------

void records_write(struct buf *out, const struct records *r, enum record_kind kind)
{
	buf_add_u8(out, '{');
	for (size_t i = 0; i < r->count; i++) {
		buf_add(out, i ? ",\n  " : "\n  ", i ? 4 : 3);
		json_write_text(out, r->list[i].key);
		buf_add(out, ": ", 2);
		if (kind == RECORD_TEXTS)
			json_write_text(out, r->list[i].value);
		else
			buf_add(out, r->list[i].value.s, r->list[i].value.len);
	}
	if (r->count)
		buf_add_u8(out, '\n');
	buf_add_u8(out, '}');
}
