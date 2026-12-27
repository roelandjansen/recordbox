// ID3v2 and ID3v1 tags: https://id3.org/id3v2.4.0-structure, https://id3.org/id3v2.3.0,
// https://id3.org/id3v2-00.

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "tags_read.h"
#include "unpack.h"

#define HEADER 10

// A frame that matters here. Two that have the same id and key are the same one, given twice; for a
// picture its bytes count too.
struct id3_frame {
	char id[5];
	struct buf key;
	struct buf value;
	bool png;
};

enum encoding {
	LATIN1 = 0,
	UTF16 = 1,		// with a byte order mark
	UTF16_BE = 2,
	UTF8 = 3,
};

enum order {
	ORDER_UNKNOWN = 0,
	ORDER_BIG,
	ORDER_LITTLE,
};

static const struct {
	char id[5];
	enum tag_text kind;
} text_frames[] = {
	{ "TIT2", TAG_TITLE },
	{ "TPE1", TAG_ARTIST },
	{ "TALB", TAG_ALBUM },
	{ "TPE2", TAG_ALBUM_ARTIST },
	{ "TPUB", TAG_LABEL },
	{ "TPE4", TAG_REMIXER },
	{ "TOPE", TAG_ORIGINAL_ARTIST },
	{ "TCOM", TAG_COMPOSER },
	{ "TEXT", TAG_LYRICIST },
	{ "TIT1", TAG_GROUPING },
	{ "TIT3", TAG_MIX_NAME },
	{ "TBPM", TAG_BPM },
	{ "TKEY", TAG_KEY },
};

//
// The names of genres
//

struct text tags_genre(size_t number)
{
	static const char *const genres[] = {
		"Blues", "Classic rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop", "Jazz", "Metal",
		"New Age", "Oldies", "Other", "Pop", "R&B", "Rap", "Reggae", "Rock", "Techno", "Industrial",
		"Alternative", "Ska", "Death metal", "Pranks", "Soundtrack", "Euro-Techno", "Ambient", "Trip-Hop",
		"Vocal", "Jazz & Funk", "Fusion", "Trance", "Classical", "Instrumental", "Acid", "House", "Game",
		"Sound clip", "Gospel", "Noise", "Alternative Rock", "Bass", "Soul", "Punk", "Space", "Meditative",
		"Instrumental Pop", "Instrumental Rock", "Ethnic", "Gothic", "Darkwave", "Techno-Industrial",
		"Electronic", "Pop-Folk", "Eurodance", "Dream", "Southern Rock", "Comedy", "Cult", "Gangsta",
		"Top 40", "Christian Rap", "Pop/Funk", "Jungle", "Native US", "Cabaret", "New Wave", "Psychedelic",
		"Rave", "Show tunes", "Trailer", "Lo-Fi", "Tribal", "Acid Punk", "Acid Jazz", "Polka", "Retro",
		"Musical", "Rock ’n’ Roll", "Hard Rock", "Folk", "Folk-Rock", "National Folk", "Swing",
		"Fast Fusion", "Bebop", "Latin", "Revival", "Celtic", "Bluegrass", "Avantgarde", "Gothic Rock",
		"Progressive Rock", "Psychedelic Rock", "Symphonic Rock", "Slow rock", "Big Band", "Chorus",
		"Easy Listening", "Acoustic", "Humour", "Speech", "Chanson", "Opera", "Chamber music", "Sonata",
		"Symphony", "Booty bass", "Primus", "Porn groove", "Satire", "Slow jam", "Club", "Tango", "Samba",
		"Folklore", "Ballad", "Power Ballad", "Rhythmic Soul", "Freestyle", "Duet", "Punk Rock",
		"Drum Solo", "A cappella", "Euro-House", "Dance Hall", "Goa music", "Drum & Bass", "Club-House",
		"Hardcore Techno", "Terror", "Indie", "BritPop", "Negerpunk", "Polsk Punk", "Beat",
		"Christian Gangsta Rap", "Heavy Metal", "Black Metal", "Crossover", "Contemporary Christian",
		"Christian rock", "Merengue", "Salsa", "Thrash Metal", "Anime", "Jpop", "Synthpop", "Abstract",
		"Art Rock", "Baroque", "Bhangra", "Big beat", "Breakbeat", "Chillout", "Downtempo", "Dub", "EBM",
		"Eclectic", "Electro", "Electroclash", "Emo", "Experimental", "Garage", "Global", "IDM",
		"Illbient", "Industro-Goth", "Jam Band", "Krautrock", "Leftfield", "Lounge", "Math Rock",
		"New Romantic", "Nu-Breakz", "Post-Punk", "Post-Rock", "Psytrance", "Shoegaze", "Space Rock",
		"Trop Rock", "World Music", "Neoclassical", "Audiobook", "Audio theatre", "Neue Deutsche Welle",
		"Podcast", "Indie-Rock", "G-Funk", "Dubstep", "Garage Rock", "Psybient",
	};

	if (number >= sizeof(genres) / sizeof(*genres))
		return (struct text){ 0 };
	return (struct text){ genres[number], strlen(genres[number]) };
}

// A number, or a name as it is.
static struct text genre_name(struct text t)
{
	uint32_t number;

	if (t.len > 3)
		return t;
	if (tags_number(t, &number)) {
		const struct text name = tags_genre(number);

		return name.len ? name : t;
	}
	if (text_equal(t, TEXT("RX")))
		return TEXT("Remix");
	if (text_equal(t, TEXT("CR")))
		return TEXT("Cover");
	return t;
}

// The first of the genres in a frame. Before ID3v2.4 they are written as "(17)", "(17)(6)" or
// "(17)Eurodisco"; a name that begins with a bracket has two of them.
static void give_genre(struct tags *tags, struct text t)
{
	const char *end;

	if (!t.len)
		return;
	if (memchr(t.s, '\0', t.len)) {
		tags_give(tags, TAG_GENRE, genre_name(tags_first(t)));
		return;
	}
	end = t.s[0] == '(' ? memchr(t.s, ')', t.len) : NULL;
	if (end)
		t = (struct text){ t.s + 1, (size_t)(end - t.s) - 1 + (t.s[1] == '(') };
	tags_give(tags, TAG_GENRE, genre_name(t));
}

//
// Texts
//

static bool is_mark(const uint8_t *p)
{
	return (p[0] == 0xff && p[1] == 0xfe) || (p[0] == 0xfe && p[1] == 0xff);
}

static void add_utf16(struct buf *out, const uint8_t *s, size_t len, enum order *order)
{
	size_t from = 0;

	len -= len % 2;
	if (len && is_mark(s))
		*order = s[0] == 0xfe ? ORDER_BIG : ORDER_LITTLE;
	if (len && *order == ORDER_UNKNOWN)
		// No mark, which is an error. The first character is most likely below U+0100.
		*order = s[0] == 0 ? ORDER_BIG : ORDER_LITTLE;
	// Where there are several texts in one frame, each of them has a mark.
	for (size_t i = 0; i <= len; i += 2) {
		if (i < len && !is_mark(s + i))
			continue;
		buf_add_utf16_lossy(out, s + from, (i - from) / 2, *order == ORDER_BIG);
		from = i + 2;
	}
}

static void add_latin1(struct buf *out, const uint8_t *s, size_t len)
{
	for (size_t i = 0; i < len; i++)
		buf_add_codepoint(out, s[i]);
}

// Adds a text as UTF-8, without the NULs at the end. `order` remembers the byte order for the next text.
static void add_text(struct buf *out, uint8_t encoding, const uint8_t *s, size_t len, enum order *order)
{
	const size_t start = out->len;

	switch (encoding) {
	case UTF16:
		add_utf16(out, s, len, order);
		break;
	case UTF16_BE:
		*order = ORDER_BIG;
		add_utf16(out, s, len, order);
		break;
	case UTF8:
		if (tags_utf8((struct text){ (const char *)s, len })) {
			buf_add(out, s, len);
			break;
		}
		// It is not what it says.
		add_latin1(out, s, len);
		break;
	default:
		add_latin1(out, s, len);
	}
	while (out->len > start && out->data[out->len - 1] == 0)
		out->len--;
}

// The length of a text that has a NUL at its end, and what is behind it.
static size_t text_end(uint8_t encoding, const uint8_t *s, size_t len, size_t *next)
{
	const size_t step = encoding == UTF16 || encoding == UTF16_BE ? 2 : 1;

	for (size_t i = 0; i + step <= len; i += step) {
		if (s[i] == 0 && s[i + step - 1] == 0) {
			*next = i + step;
			return i;
		}
	}
	*next = len;
	return len;
}

//
// The list of frames
//

static void free_frame(struct id3_frame *f)
{
	buf_free(&f->key);
	buf_free(&f->value);
}

void id3_free(struct id3 *id3)
{
	for (size_t i = 0; i < id3->count; i++)
		free_frame(&id3->frames[i]);
	free(id3->frames);
	memset(id3, 0, sizeof(*id3));
}

static bool same_bytes(const struct buf *a, const struct buf *b)
{
	return text_equal(tags_text(a), tags_text(b));
}

// Puts a frame at the end, in the place of an earlier one that is the same. One without a text does not
// take the place of one that has it, unless that one is from another tag, before `first`.
static void insert(struct id3 *id3, struct id3_frame *f, size_t *first)
{
	struct id3_frame *frames;

	if (f->key.failed || f->value.failed) {
		id3->failed = true;
		free_frame(f);
		return;
	}
	for (size_t i = 0; i < id3->count; i++) {
		struct id3_frame *old = &id3->frames[i];

		if (strcmp(old->id, f->id) != 0 || !same_bytes(&old->key, &f->key))
			continue;
		if (strcmp(f->id, "APIC") == 0 && !same_bytes(&old->value, &f->value))
			continue;

		struct id3_frame keep = *old;

		if (i < *first) {
			(*first)--;
		} else if (!f->value.len && old->value.len) {
			keep = *f;
			*f = *old;
		}
		free_frame(&keep);
		memmove(old, old + 1, (id3->count - i - 1) * sizeof(*old));
		id3->count--;
		break;
	}
	frames = realloc(id3->frames, (id3->count + 1) * sizeof(*frames));
	if (!frames) {
		id3->failed = true;
		free_frame(f);
		return;
	}
	id3->frames = frames;
	id3->frames[id3->count++] = *f;
}

static struct id3_frame *find(const struct id3 *id3, const char *id, size_t first)
{
	for (size_t i = first; i < id3->count; i++) {
		if (strcmp(id3->frames[i].id, id) == 0)
			return &id3->frames[i];
	}
	return NULL;
}

//
// Dates
//

#define DATE_PARTS 6

// A date has the form 2024-05-31T23:59:59, and can end after any of its parts.
struct date {
	unsigned part[DATE_PARTS];
	size_t count;
};

// The next number of a date, of `size` digits; some programs write a space for a zero, or leave it out.
static bool date_part(const uint8_t **s, const uint8_t *end, char before, size_t size, unsigned *v)
{
	size_t n = 0;
	bool any = false;

	*v = 0;
	if (before && (*s == end || *(*s)++ != (uint8_t)before))
		return false;
	if ((size_t)(end - *s) < size)
		return false;
	for (; n < size; n++) {
		const uint8_t c = (*s)[n];

		if (c == ' ')
			continue;
		if (c < '0' || c > '9') {
			if (before && (c == '-' || c == 'T' || c == ':'))
				break;
			return false;
		}
		*v = *v * 10 + (unsigned)(c - '0');
		any = true;
	}
	*s += n;
	return any && (size < 4 || n == size);
}

static struct date date_read(const struct buf *b)
{
	static const char before[DATE_PARTS] = { 0, '-', '-', 'T', ':', ':' };
	const size_t len = b->len < 19 ? b->len : 19;
	const uint8_t *s = b->data;
	const uint8_t *end = s + len;
	struct date d = { 0 };
	bool separate = false;

	for (size_t i = 0; i < b->len; i++) {
		if (b->data[i] >= 0x80)
			return d;
		separate |= i < len && (b->data[i] == '-' || b->data[i] == ':');
	}
	while (s && d.count < DATE_PARTS) {
		const char c = separate || d.count == 3 ? before[d.count] : 0;

		if (s == end || !date_part(&s, end, c, d.count ? 2 : 4, &d.part[d.count]))
			break;
		d.count++;
	}
	return d;
}

// Up to the first part that is impossible.
static void date_write(struct buf *out, const struct date *d)
{
	static const unsigned most[DATE_PARTS] = { 9999, 12, 31, 23, 59, 59 };
	static const char *const forms[DATE_PARTS] = { "%04u", "-%02u", "-%02u", "T%02u", ":%02u", ":%02u" };
	char part[16];

	out->len = 0;
	for (size_t i = 0; i < d->count && d->part[i] <= most[i]; i++) {
		const int n = snprintf(part, sizeof(part), forms[i], d->part[i]);

		buf_add(out, part, (size_t)n);
	}
}

// Two numbers of two digits.
static bool pair(const struct id3_frame *f, unsigned *a, unsigned *b)
{
	const uint8_t *s = f ? f->value.data : NULL;

	if (!s || f->value.len != 4)
		return false;
	return date_part(&s, s + 4, 0, 2, a) && date_part(&s, s + 2, 0, 2, b);
}

// ID3v2.3 has the year, the day with the month, and the time in three frames.
static void join_date(struct id3 *id3, size_t first)
{
	struct id3_frame *f = find(id3, "TDRC", first);
	struct date d;

	if (!f)
		return;
	d = date_read(&f->value);
	if (d.count != 1 || !pair(find(id3, "TDAT", first), &d.part[2], &d.part[1]))
		return;
	d.count = 3;
	if (pair(find(id3, "TIME", first), &d.part[3], &d.part[4]))
		d.count = 5;
	date_write(&f->value, &d);
	f->key.len = 0;
	buf_add(&f->key, f->value.data, f->value.len);
	if (f->key.failed || f->value.failed)
		id3->failed = true;
}

//
// Frames
//

// What the frames of older versions are called in ID3v2.4, for those that matter here.
static void rename_frame(char id[5], uint8_t version)
{
	static const char old2[][2][5] = {
		{ "TBP", "TBPM" },
		{ "COM", "COMM" }, { "PIC", "APIC" }, { "TAL", "TALB" }, { "TCM", "TCOM" }, { "TCO", "TCON" },
		{ "TKE", "TKEY" }, { "TP1", "TPE1" }, { "TP2", "TPE2" }, { "TP4", "TPE4" }, { "TPA", "TPOS" },
		{ "TPB", "TPUB" }, { "TRD", "TDRC" }, { "TRK", "TRCK" }, { "TT1", "TIT1" }, { "TT2", "TIT2" },
		{ "TT3", "TIT3" }, { "TYE", "TDRC" },
	};

	if (version == 3 && strcmp(id, "TYER") == 0)
		memcpy(id, "TDRC", 5);
	for (size_t i = 0; version < 4 && i < sizeof(old2) / sizeof(*old2); i++) {
		if (strcmp(id, old2[i][0]) == 0) {
			memcpy(id, old2[i][1], 5);
			return;
		}
	}
}

static bool is_text(const char *id)
{
	static const char other[][5] = { "TCON", "TRCK", "TPOS", "TDRC", "TDAT", "TIME" };

	for (size_t i = 0; i < sizeof(text_frames) / sizeof(*text_frames); i++) {
		if (strcmp(id, text_frames[i].id) == 0)
			return true;
	}
	for (size_t i = 0; i < sizeof(other) / sizeof(*other); i++) {
		if (strcmp(id, other[i]) == 0)
			return true;
	}
	return false;
}

// Reads what is in a frame. False when it cannot be used.
static bool read_picture(struct id3_frame *f, const uint8_t *s, size_t len, uint8_t version)
{
	const uint8_t encoding = s[0];
	size_t at = 1;
	size_t next;

	if (version == 2) {
		if (len < 4)
			return false;
		f->png = memcmp(s + 1, "PNG", 3) == 0;
		at = 4;
	} else {
		const size_t n = text_end(LATIN1, s + 1, len - 1, &next);

		f->png = tags_is_png((struct text){ (const char *)s + 1, n });
		at += next;
	}
	if (at >= len)
		return false;
	at++;		// what the picture is of
	text_end(encoding, s + at, len - at, &next);
	at += next;
	buf_add(&f->key, s, at);
	buf_add(&f->value, s + at, len - at);
	return true;
}

static bool read_frame(struct id3_frame *f, const uint8_t *s, size_t len, uint8_t version)
{
	enum order order = ORDER_UNKNOWN;

	if (!len || s[0] > UTF8)
		return false;
	if (strcmp(f->id, "APIC") == 0)
		return read_picture(f, s, len, version);
	if (strcmp(f->id, "COMM") == 0) {
		size_t next;

		if (len < 4)
			return false;

		const size_t n = text_end(s[0], s + 4, len - 4, &next);

		buf_add(&f->key, s + 1, 3);
		add_text(&f->key, s[0], s + 4, n, &order);
		add_text(&f->value, s[0], s + 4 + next, len - 4 - next, &order);
		return true;
	}
	add_text(&f->value, s[0], s + 1, len - 1, &order);
	if (strcmp(f->id, "TDRC") == 0) {
		const struct date d = date_read(&f->value);

		date_write(&f->value, &d);
		buf_add(&f->key, f->value.data, f->value.len);
		return f->value.len > 0;
	}
	return true;
}

// Unsynchronisation puts a zero byte behind each 0xff, so that nothing looks like the start of sound.
static size_t remove_zeros(uint8_t *s, size_t len)
{
	size_t to = 0;

	for (size_t i = 0; i < len; i++) {
		s[to++] = s[i];
		if (s[i] == 0xff && i + 1 < len && s[i + 1] == 0)
			i++;
	}
	return to;
}

static bool can_have_zeros(const uint8_t *s, size_t len)
{
	for (size_t i = 0; i + 1 < len; i++) {
		if (s[i] == 0xff && s[i + 1] >= 0xe0)
			return false;
	}
	return true;
}

struct frame_flags {
	bool unsync;
	bool packed;
	bool encrypted;
	size_t extra;		// bytes before the content
};

static struct frame_flags flags_of(uint16_t v, uint8_t version)
{
	struct frame_flags f = { 0 };

	if (version == 3) {
		f.packed = v & 0x80;
		f.encrypted = v & 0x40;
		f.extra = (v & 0x20 ? 1u : 0u) + (f.encrypted ? 1u : 0u) + (f.packed ? 4u : 0u);
	} else if (version == 4) {
		f.packed = v & 0x08;
		f.encrypted = v & 0x04;
		f.unsync = v & 0x02;
		f.extra = (v & 0x40 ? 1u : 0u) + (f.encrypted ? 1u : 0u) + (f.packed || v & 0x01 ? 4u : 0u);
	}
	return f;
}

static uint32_t synchsafe(const uint8_t *p)
{
	return (uint32_t)(p[0] & 0x7f) << 21 | (uint32_t)(p[1] & 0x7f) << 14 | (uint32_t)(p[2] & 0x7f) << 7 | (p[3] & 0x7f);
}

// Takes the content of one frame, which can change `s`.
static void take_frame(struct id3 *id3, struct id3_frame *f, uint8_t *s, size_t len, struct frame_flags flags, const struct id3_header *h, size_t *first)
{
	struct buf whole = { 0 };

	if (flags.encrypted || len <= flags.extra)
		return;
	s += flags.extra;
	len -= flags.extra;
	if (flags.unsync || (h->version == 4 && h->unsync && can_have_zeros(s, len)))
		len = remove_zeros(s, len);
	if (flags.packed) {
		if (!zlib_unpack(&whole, s, len, MAX_PART)) {
			id3->failed |= whole.failed;
			buf_free(&whole);
			return;
		}
		s = whole.data;
		len = whole.len;
	}
	if (read_frame(f, s, len, h->version))
		insert(id3, f, first);
	else
		free_frame(f);
	buf_free(&whole);
}

static void read_frames(struct id3 *id3, uint8_t *s, size_t len, const struct id3_header *h, size_t *first)
{
	const size_t header = h->version == 2 ? 6 : 10;

	for (size_t at = 0; len - at >= header && s[at] != 0;) {
		const uint8_t *p = s + at;
		const size_t id_len = h->version == 2 || (h->version == 3 && !p[3]) ? 3 : 4;
		struct frame_flags flags = { 0 };
		struct id3_frame f = { 0 };
		size_t size;

		if (h->version == 2) {
			size = get_be32(p + 2) & 0xffffff;
		} else {
			size = h->version == 4 ? synchsafe(p + 4) : get_be32(p + 4);
			flags = flags_of(get_be16(p + 8), h->version);
		}
		memcpy(f.id, p, id_len);
		rename_frame(f.id, h->version == 3 && id_len == 3 ? 2 : h->version);
		at += header;
		if (size > len - at)
			size = len - at;
		if (is_text(f.id) || strcmp(f.id, "COMM") == 0 || strcmp(f.id, "APIC") == 0)
			take_frame(id3, &f, s + at, size, flags, h, first);
		at += size;
	}
}

//
// Tags
//

bool id3_header_read(struct source *s, uint64_t at, struct id3_header *h)
{
	uint8_t b[HEADER];
	uint8_t more[4];

	memset(h, 0, sizeof(*h));
	if (!source_read(s, at, b, sizeof(b)) || memcmp(b, "ID3", 3) != 0 || b[3] < 2 || b[3] > 4)
		return false;
	// Bit 6 in the first version is a compression that was never made.
	if (b[3] == 2 && b[5] & 0x40)
		return false;
	h->version = b[3];
	h->unsync = b[5] & 0x80;
	h->frames = at + HEADER;
	h->end = h->frames + synchsafe(b + 6);
	if (b[5] & 0x40) {
		if (!source_read(s, h->frames, more, sizeof(more)))
			return false;
		h->frames += b[3] == 4 ? synchsafe(more) : (uint64_t)get_be32(more) + 4;
		if (h->frames > h->end)
			h->frames = h->end;
	}
	return true;
}

void id3_read(struct id3 *id3, struct source *s, const struct id3_header *h)
{
	const uint64_t end = h->end < s->size ? h->end : s->size;
	uint64_t len = end > h->frames ? end - h->frames : 0;
	size_t first = id3->count;
	struct buf b = { 0 };

	id3->found = true;
	if (len > MAX_PART)
		len = MAX_PART;
	if (len && source_add(s, h->frames, len, &b)) {
		if (h->version < 4 && h->unsync)
			b.len = remove_zeros(b.data, b.len);
		read_frames(id3, b.data, b.len, h, &first);
		if (h->version == 3)
			join_date(id3, first);
	}
	id3->failed |= b.failed;
	buf_free(&b);
}

// "3" or "3/12".
static void give_number(struct tags *tags, enum tag_text kind, struct text t)
{
	struct text rest = { 0 };
	uint32_t v;

	for (size_t i = 0; i < t.len; i++) {
		if (t.s[i] != '/' && t.s[i] != '\0')
			continue;
		rest = text_trim((struct text){ t.s + i + 1, t.len - i - 1 });
		if (!tags_number(rest, &v))
			return;
		t.len = i;
	}
	t = text_trim(t);
	if (tags_number(t, &v))
		tags_give(tags, kind, t);
}

void id3_give(const struct id3 *id3, struct tags *tags)
{
	for (size_t i = 0; i < id3->count; i++) {
		const struct id3_frame *f = &id3->frames[i];
		const struct text t = tags_text(&f->value);

		if (strcmp(f->id, "APIC") == 0)
			tags_give_picture(tags, f->value.data, f->value.len, f->png);
		else if (strcmp(f->id, "COMM") == 0)
			tags_give(tags, TAG_COMMENT, tags_first(t));
		else if (strcmp(f->id, "TDRC") == 0)
			tags_give(tags, TAG_DATE, t);
		else if (strcmp(f->id, "TCON") == 0)
			give_genre(tags, t);
		else if (strcmp(f->id, "TRCK") == 0)
			give_number(tags, TAG_TRACK, t);
		else if (strcmp(f->id, "TPOS") == 0)
			give_number(tags, TAG_DISC, t);
		for (size_t j = 0; j < sizeof(text_frames) / sizeof(*text_frames); j++) {
			if (strcmp(f->id, text_frames[j].id) == 0)
				tags_give(tags, text_frames[j].kind, tags_first(t));
		}
	}
	if (id3->failed)
		tags->texts[0].failed = true;
}

bool id3_old_read(struct tags *tags, struct source *s)
{
	static const struct {
		enum tag_text kind;
		uint8_t at;
		uint8_t len;
	} fields[] = { { TAG_TITLE, 3, 30 }, { TAG_ARTIST, 33, 30 }, { TAG_ALBUM, 63, 30 }, { TAG_YEAR, 93, 4 }, { TAG_COMMENT, 97, 30 } };
	uint8_t b[128];
	char number[8];

	if (s->size < sizeof(b) || !source_read(s, s->size - sizeof(b), b, sizeof(b)) || memcmp(b, "TAG", 3) != 0)
		return false;

	const uint8_t track = b[125] == 0 ? b[126] : 0;

	for (size_t i = 0; i < sizeof(fields) / sizeof(*fields); i++) {
		struct buf t = { 0 };

		for (size_t j = 0; j < fields[i].len; j++) {
			const uint8_t c = b[fields[i].at + j];

			if (c && (fields[i].kind != TAG_COMMENT || !track || j < 28))
				buf_add_codepoint(&t, c);
		}
		if (t.len)
			tags_give(tags, fields[i].kind, tags_text(&t));
		if (t.failed)
			tags->texts[0].failed = true;
		buf_free(&t);
	}
	if (track) {
		const int n = snprintf(number, sizeof(number), "%u", (unsigned)track);

		tags_give(tags, TAG_TRACK, (struct text){ number, (size_t)n });
	}
	if (tags_genre(b[127]).len)
		tags_give(tags, TAG_GENRE, tags_genre(b[127]));
	return true;
}
