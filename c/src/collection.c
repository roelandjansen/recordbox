#include "collection.h"

#include <stdio.h>
#include <string.h>

#define MAX_DEPTH 256				// folders in folders

static void add(struct buf *out, const char *s)
{
	buf_add(out, s, strlen(s));
}

static bool say(struct buf *error, const char *text)
{
	add(error, text);
	return false;
}

//
// Reading
//

struct reader {
	struct collection *c;
	struct buf open;			// the numbers of the playlists and folders that are open
	bool in_collection;
	bool found;
	int64_t track;				// that is open, or -1
};

static struct text value_of(const struct xml *x, struct text name)
{
	for (size_t i = 0; i < x->attribute_count; i++) {
		if (text_equal(x->attributes[i].name, name))
			return x->attributes[i].value;
	}
	return (struct text){ 0 };
}

// Gives the number of the new item.
static int64_t add_item(struct reader *r, enum collection_kind kind, struct text text, int64_t parent, bool attributes)
{
	struct collection *const c = r->c;
	struct collection_item item = { .kind = kind, .parent = parent, .text = text, .first = c->memory[1].len / sizeof(struct xml_attribute) };

	if (attributes) {
		item.count = c->xml.attribute_count;
		buf_add(&c->memory[1], c->xml.attributes, item.count * sizeof(struct xml_attribute));
	}
	buf_add(&c->memory[0], &item, sizeof(item));
	return (int64_t)(c->memory[0].len / sizeof(item)) - 1;
}

static int64_t open_node(const struct reader *r)
{
	int64_t n = -1;

	if (r->open.len)
		memcpy(&n, r->open.data + r->open.len - sizeof(n), sizeof(n));
	return n;
}

// Takes an element with what is in it, as it is written. Its attributes must not be read, as that changes them.
static bool read_raw(struct reader *r, struct buf *error)
{
	struct xml *const x = &r->c->xml;
	const size_t depth = x->depth;
	const char *const from = x->written.s;

	for (;;) {
		switch (xml_next(x)) {
		case XML_WRONG:
			buf_add(error, x->error.data, x->error.len);
			return false;
		case XML_END:
			return say(error, "the file ends inside an element (is it cut off?)");
		case XML_CLOSE:
			if (x->depth < depth) {
				add_item(r, COLLECTION_RAW, (struct text){ from, (size_t)(x->written.s + x->written.len - from) }, r->track, false);
				return true;
			}
			break;
		default:
			break;
		}
	}
}

static bool is_cue(struct text type)
{
	type = text_trim(type);
	return type.len == 0 || text_equal(type, TEXT("0")) || text_equal(type, TEXT("4"));
}

static bool read_element(struct reader *r, bool empty, struct buf *error)
{
	struct xml *const x = &r->c->xml;
	const struct text name = x->name;
	const bool is_track = text_equal(name, TEXT("TRACK"));

	if (r->in_collection && r->track >= 0 && !is_track) {
		const bool tempo = text_equal(name, TEXT("TEMPO"));
		const bool mark = text_equal(name, TEXT("POSITION_MARK"));

		if (!empty && !tempo && !mark)
			return read_raw(r, error);
		xml_read_attributes(x);
		add_item(r, tempo ? COLLECTION_TEMPO : mark && is_cue(value_of(x, TEXT("Type"))) ? COLLECTION_MARK : COLLECTION_OTHER, name, r->track, true);
		return true;
	}
	xml_read_attributes(x);
	if (text_equal(name, TEXT("COLLECTION"))) {
		r->in_collection = !empty;
		r->found = true;
		r->c->entries = value_of(x, TEXT("Entries"));
	} else if (is_track && r->in_collection) {
		const int64_t n = add_item(r, COLLECTION_TRACK, name, -1, true);

		if (!empty)
			r->track = n;
	} else if (is_track && r->open.len) {
		add_item(r, COLLECTION_KEY, value_of(x, TEXT("Key")), open_node(r), false);
	} else if (text_equal(name, TEXT("NODE"))) {
		const int64_t n = add_item(r, COLLECTION_NODE, name, open_node(r), true);

		r->found = true;
		if (!empty) {
			if (r->open.len / sizeof(n) >= MAX_DEPTH)
				return say(error, "playlists are nested more than 256 levels deep");
			buf_add(&r->open, &n, sizeof(n));
		}
	}
	return true;
}

static void close_element(struct reader *r, struct text name)
{
	if (text_equal(name, TEXT("COLLECTION"))) {
		r->in_collection = false;
		r->track = -1;
	} else if (text_equal(name, TEXT("TRACK")) && r->in_collection) {
		r->track = -1;
	} else if (text_equal(name, TEXT("NODE")) && r->open.len) {
		r->open.len -= sizeof(int64_t);
	}
}

static bool read_all(struct reader *r, struct buf *error)
{
	struct xml *const x = &r->c->xml;

	for (;;) {
		const enum xml_event e = xml_next(x);

		if (e == XML_WRONG) {
			buf_add(error, x->error.data, x->error.len);
			return false;
		}
		// One that is cut off is not taken in part.
		if (e == XML_END)
			return (x->depth == 0 || say(error, "the file ends before it is complete (is it cut off?)")) && (r->found || say(error, "there is no collection in it"));
		if (e == XML_CLOSE)
			close_element(r, x->name);
		else if (!read_element(r, e == XML_EMPTY, error))
			return false;
		if (r->open.failed || r->c->memory[0].failed || r->c->memory[1].failed)
			return say(error, "out of memory");
	}
}

bool collection_read(struct text text, struct collection *c, struct buf *error)
{
	struct reader r = { .c = c, .track = -1 };
	const bool done = xml_start(&c->xml, text) ? read_all(&r, error) : say(error, "out of memory");

	buf_free(&r.open);
	if (!done)
		return false;
	c->items = (const struct collection_item *)(const void *)c->memory[0].data;
	c->item_count = c->memory[0].len / sizeof(*c->items);
	c->attributes = (const struct xml_attribute *)(const void *)c->memory[1].data;
	c->attribute_count = c->memory[1].len / sizeof(*c->attributes);
	c->wrong = c->xml.wrong;
	return true;
}

void collection_free(struct collection *c)
{
	xml_free(&c->xml);
	buf_free(&c->memory[0]);
	buf_free(&c->memory[1]);
	*c = (struct collection){ 0 };
}

static int hex(char c)
{
	return c >= '0' && c <= '9' ? c - '0' : (c | 0x20) >= 'a' && (c | 0x20) <= 'f' ? (c | 0x20) - 'a' + 10 : -1;
}

void collection_read_location(struct buf *out, struct text location)
{
	static const struct text starts[] = { { "file://localhost", 16 }, { "file://", 7 } };
	struct buf path = { 0 };

	for (size_t i = 0; i < 2; i++) {
		if (text_starts_with(location, starts[i])) {
			location = (struct text){ location.s + starts[i].len, location.len - starts[i].len };
			break;
		}
	}
	for (size_t i = 0; i < location.len; i++) {
		const char c = location.s[i];

		if (c == '%' && location.len - i > 2 && hex(location.s[i + 1]) >= 0 && hex(location.s[i + 2]) >= 0) {
			buf_add_u8(&path, (uint8_t)(hex(location.s[i + 1]) << 4 | hex(location.s[i + 2])));
			i += 2;
		} else {
			buf_add_u8(&path, (uint8_t)c);
		}
	}
	buf_add_utf8_lossy(out, path.data, path.len);
	out->failed = out->failed || path.failed;
	buf_free(&path);
}

//
// Writing
//

void collection_write_location(struct buf *out, struct text path)
{
	add(out, "file://localhost");
	for (size_t i = 0; i < path.len; i++) {
		static const char digits[] = "0123456789ABCDEF";
		const uint8_t c = (uint8_t)path.s[i];

		if ((c >= '0' && c <= '9') || ((c | 0x20) >= 'a' && (c | 0x20) <= 'z') || (c && strchr("/-_.~", c))) {
			buf_add_u8(out, c);
		} else {
			buf_add_u8(out, '%');
			buf_add_u8(out, (uint8_t)digits[c >> 4]);
			buf_add_u8(out, (uint8_t)digits[c & 15]);
		}
	}
}

static void add_whole(struct buf *out, size_t n)
{
	char s[24];

	snprintf(s, sizeof(s), "%zu", n);
	add(out, s);
}

static void add_attributes(struct buf *out, const struct xml_attribute *attributes, size_t count)
{
	for (size_t i = 0; i < count; i++)
		xml_write_attribute(out, attributes[i].name, attributes[i].value);
}

void collection_write_start(struct buf *out, size_t tracks)
{
	add(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<DJ_PLAYLISTS Version=\"1.0.0\">\n");
	add(out, "  <PRODUCT Name=\"recordbox\" Version=\"1.0\" Company=\"\"/>\n  <COLLECTION Entries=\"");
	add_whole(out, tracks);
	add(out, "\">\n");
}

void collection_write_track(struct buf *out, struct text id, const struct xml_attribute *attributes, size_t count)
{
	add(out, "    <TRACK");
	xml_write_attribute(out, TEXT("TrackID"), id);
	add_attributes(out, attributes, count);
	add(out, ">\n");
}

void collection_write_track_end(struct buf *out)
{
	add(out, "    </TRACK>\n");
}

void collection_write_element(struct buf *out, struct text name, const struct xml_attribute *attributes, size_t count)
{
	add(out, "      <");
	buf_add(out, name.s, name.len);
	add_attributes(out, attributes, count);
	add(out, "/>\n");
}

void collection_write_raw(struct buf *out, struct text written)
{
	add(out, "      ");
	buf_add(out, written.s, written.len);
	add(out, "\n");
}

void collection_write_tempo(struct buf *out, uint32_t ms, uint16_t bpm100, uint16_t beat)
{
	char s[160];

	snprintf(s, sizeof(s), "      <TEMPO Inizio=\"%.3f\" Bpm=\"%.2f\" Metro=\"4/4\" Battito=\"%u\"/>\n", ms * 0.001, bpm100 * 0.01, (unsigned)beat);
	add(out, s);
}

void collection_write_mark(struct buf *out, const struct collection_mark *m)
{
	// Room for the largest numbers that there are.
	char s[400];

	add(out, "      <POSITION_MARK");
	xml_write_attribute(out, TEXT("Name"), m->name);
	snprintf(s, sizeof(s), " Type=\"%d\" Start=\"%.3f\"", m->loop ? 4 : 0, m->start);
	add(out, s);
	if (m->loop) {
		snprintf(s, sizeof(s), " End=\"%.3f\"", m->end);
		add(out, s);
	}
	snprintf(s, sizeof(s), " Num=\"%d\"", (int)m->number);
	add(out, s);
	if (m->colored) {
		snprintf(s, sizeof(s), " Red=\"%u\" Green=\"%u\" Blue=\"%u\"", (unsigned)m->color[0], (unsigned)m->color[1], (unsigned)m->color[2]);
		add(out, s);
	}
	add(out, "/>\n");
}

static void indent(struct buf *out, size_t depth)
{
	for (size_t i = 0; i < depth + 3; i++)
		add(out, "  ");
}

void collection_write_playlists(struct buf *out, size_t count)
{
	add(out, "  </COLLECTION>\n  <PLAYLISTS>\n    <NODE Type=\"0\" Name=\"ROOT\" Count=\"");
	add_whole(out, count);
	add(out, "\">\n");
}

void collection_write_folder(struct buf *out, size_t depth, struct text name, size_t count)
{
	indent(out, depth);
	add(out, "<NODE Type=\"0\"");
	xml_write_attribute(out, TEXT("Name"), name);
	add(out, " Count=\"");
	add_whole(out, count);
	add(out, "\">\n");
}

void collection_write_list(struct buf *out, size_t depth, struct text name, size_t count)
{
	indent(out, depth);
	add(out, "<NODE");
	xml_write_attribute(out, TEXT("Name"), name);
	add(out, " Type=\"1\" KeyType=\"0\" Entries=\"");
	add_whole(out, count);
	add(out, "\">\n");
}

void collection_write_key(struct buf *out, size_t depth, struct text key)
{
	indent(out, depth + 1);
	add(out, "<TRACK");
	xml_write_attribute(out, TEXT("Key"), key);
	add(out, "/>\n");
}

void collection_write_node_end(struct buf *out, size_t depth)
{
	indent(out, depth);
	add(out, "</NODE>\n");
}

void collection_write_end(struct buf *out)
{
	add(out, "    </NODE>\n  </PLAYLISTS>\n</DJ_PLAYLISTS>\n");
}
