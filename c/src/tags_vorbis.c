// FLAC (RFC 9639), Vorbis in OGG (https://xiph.org/vorbis/doc/Vorbis_I_spec.html, RFC 3533), and the
// comments both have (https://xiph.org/vorbis/doc/v-comment.html).

#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "tags_read.h"

//
// Pictures
//

// The picture block of FLAC, which OGG has as text. False when it is damaged.
bool flac_picture(struct tags *tags, const uint8_t *data, size_t len)
{
	size_t at = 8;
	size_t n;
	bool png;

	if (len < 32)
		return false;
	// The type of the file.
	n = get_be32(data + 4);
	if (n > len - at)
		return false;

	const struct text mime = tags_cut((struct text){ (const char *)data + at, n });

	if (!tags_utf8(mime))
		return false;
	png = tags_is_png(mime);
	at += n;
	// The description.
	if (len - at < 4)
		return false;
	n = get_be32(data + at);
	at += 4;
	if (n < len - at)
		at += n;
	// The size of the picture, its colours, and then its bytes.
	if (len - at < 20)
		return false;
	n = get_be32(data + at + 16);
	at += 20;
	if (n > len - at)
		return false;
	tags_give_picture(tags, data + at, n, png);
	return true;
}

static int base64_digit(char c)
{
	static const char digits[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	const char *p = c ? strchr(digits, c) : NULL;

	return p ? (int)(p - digits) : -1;
}

static bool base64_read(struct buf *out, struct text t)
{
	size_t pad = 0;
	uint32_t v = 0;
	size_t i;

	if (t.len % 4 != 0)
		return false;
	while (pad < 2 && t.len && t.s[t.len - 1] == '=') {
		t.len--;
		pad++;
	}
	if (!buf_reserve(out, t.len / 4 * 3 + 3))
		return false;
	for (i = 0; i < t.len; i++) {
		const int digit = base64_digit(t.s[i]);

		if (digit < 0)
			return false;
		v = v << 6 | (uint32_t)digit;
		if (i % 4 == 0)
			continue;
		buf_add_u8(out, (uint8_t)(v >> (6 - i % 4 * 2)));
	}
	return true;
}

static void give_base64(struct tags *tags, struct text t, bool is_block)
{
	static const uint8_t png[] = { 0x89, 'P', 'N', 'G', '\r', '\n', 0x1a, '\n' };
	struct buf b = { 0 };

	if (base64_read(&b, t)) {
		if (is_block)
			flac_picture(tags, b.data, b.len);
		else
			tags_give_picture(tags, b.data, b.len, b.len >= sizeof(png) && memcmp(b.data, png, sizeof(png)) == 0);
	}
	if (b.failed)
		tags->picture.failed = true;
	buf_free(&b);
}

//
// Comments
//

static const struct {
	const char *key;
	enum tag_text kind;
} comments[] = {
	{ "TITLE", TAG_TITLE },
	{ "ARTIST", TAG_ARTIST },
	{ "ALBUM", TAG_ALBUM },
	{ "GENRE", TAG_GENRE },
	{ "COMMENT", TAG_COMMENT },
	{ "ALBUMARTIST", TAG_ALBUM_ARTIST },
	{ "LABEL", TAG_LABEL },
	{ "ORGANIZATION", TAG_LABEL },
	{ "REMIXER", TAG_REMIXER },
	{ "MIXARTIST", TAG_REMIXER },
	{ "COMPOSER", TAG_COMPOSER },
	{ "LYRICIST", TAG_LYRICIST },
	{ "GROUPING", TAG_GROUPING },
	{ "SUBTITLE", TAG_MIX_NAME },
	{ "DATE", TAG_DATE },
	{ "YEAR", TAG_YEAR },
	{ "BPM", TAG_BPM },
	{ "INITIALKEY", TAG_KEY },
	{ "KEY", TAG_KEY },
	{ "DISCNUMBER", TAG_DISC },
};

// "3", "3/12", or something like "A1", which is no number.
static void give_track(struct tags *tags, struct text t)
{
	const char *slash = t.len ? memchr(t.s, '/', t.len) : NULL;
	uint32_t v;

	if (slash)
		t.len = (size_t)(slash - t.s);
	if (tags_number(t, &v))
		tags_set(tags, TAG_TRACK, t);
	else
		tags_give(tags, TAG_TRACK, t);
}

static void give_comment(struct tags *tags, struct text t)
{
	const char *equals = t.len ? memchr(t.s, '=', t.len) : NULL;
	struct text key;

	if (!equals)
		return;
	key = (struct text){ t.s, (size_t)(equals - t.s) };
	t.s = equals + 1;
	t.len -= key.len + 1;
	if (tags_same_key(key, TEXT("METADATA_BLOCK_PICTURE")) || tags_same_key(key, TEXT("COVERART"))) {
		if (!tags->has_picture)
			give_base64(tags, t, key.len > 8);
		return;
	}
	if (!tags_utf8(t))
		return;
	t = tags_cut(t);
	if (tags_same_key(key, TEXT("TRACKNUMBER")))
		give_track(tags, t);
	for (size_t i = 0; i < sizeof(comments) / sizeof(*comments); i++) {
		if (tags_same_key(key, (struct text){ comments[i].key, strlen(comments[i].key) }))
			tags_give(tags, comments[i].kind, t);
	}
}

void vorbis_read(struct tags *tags, struct source *s, uint64_t at, uint64_t len)
{
	const uint64_t end = at + len;
	uint32_t count;
	uint32_t n;

	// The name of the program that wrote them is first.
	if (!source_le32(s, at, &n) || n > len || !source_le32(s, at + 4 + n, &count))
		return;
	at += 8 + (uint64_t)n;
	for (uint32_t i = 0; i < count && at + 4 <= end; i++) {
		struct buf b = { 0 };

		if (!source_le32(s, at, &n) || n > end - at - 4)
			return;
		if (source_add(s, at + 4, n, &b))
			give_comment(tags, tags_text(&b));
		if (b.failed)
			tags->texts[0].failed = true;
		buf_free(&b);
		at += 4 + (uint64_t)n;
	}
}

//
// FLAC
//

#define BLOCK_INFO 0
#define BLOCK_COMMENTS 4
#define BLOCK_PICTURE 6

bool flac_info_read(struct flac_info *info, struct source *s, uint64_t at)
{
	uint8_t b[18];

	if (!source_read(s, at, b, sizeof(b)))
		return false;

	const uint32_t v = get_be32(b + 10);

	info->sample_rate = v >> 12;
	info->bit_depth = (v >> 4 & 31) + 1;
	// 36 bits.
	info->samples = (uint64_t)(v & 15) << 32 | get_be32(b + 14);
	return true;
}

struct block {
	uint8_t kind;
	bool last;
	uint64_t at;
	uint32_t len;
};

static bool next_block(struct source *s, uint64_t *at, struct block *b)
{
	uint32_t v;

	if (!source_be32(s, *at, &v))
		return false;
	b->kind = v >> 24 & 0x7f;
	b->last = v >> 31;
	b->at = *at + 4;
	b->len = v & 0xffffff;
	*at = b->at + b->len;
	return true;
}

bool tags_flac(struct tags *tags, struct source *s)
{
	struct tags pictures = { 0 };
	struct flac_info info;
	struct id3_header h;
	struct id3 id3 = { 0 };
	struct block b;
	uint64_t at = 0;
	char mark[4];
	bool comments_found = false;

	if (id3_header_read(s, 0, &h)) {
		id3_read(&id3, s, &h);
		at = h.end;
	}
	if (!source_read(s, at, mark, sizeof(mark)) || memcmp(mark, "fLaC", 4) != 0) {
		id3_free(&id3);
		return false;
	}
	at += 4;
	if (!next_block(s, &at, &b) || b.kind != BLOCK_INFO || b.len < 18 || !flac_info_read(&info, s, b.at)) {
		id3_free(&id3);
		return false;
	}
	while (!b.last && next_block(s, &at, &b)) {
		if (b.kind == BLOCK_COMMENTS && b.len) {
			// There should be only one. The last counts.
			tags_clear(tags);
			vorbis_read(tags, s, b.at, b.len);
			comments_found = true;
		} else if (b.kind == BLOCK_PICTURE && !pictures.has_picture) {
			struct buf data = { 0 };

			if (source_add(s, b.at, b.len, &data))
				flac_picture(&pictures, data.data, data.len);
			if (data.failed)
				pictures.picture.failed = true;
			buf_free(&data);
		}
	}
	if (!comments_found && !pictures.has_picture)
		id3_give(&id3, tags);
	if (pictures.has_picture)
		tags_give_picture(tags, pictures.picture.data, pictures.picture.len, pictures.png);
	if (pictures.picture.failed)
		tags->picture.failed = true;
	tags_free(&pictures);
	id3_free(&id3);

	tags->sample_rate = info.sample_rate;
	tags->bit_depth = info.bit_depth;
	if (info.sample_rate)
		tags->duration_ms = info.samples * 1000 / info.sample_rate;
	if (tags->duration_ms && at < s->size)
		tags->bitrate = (uint32_t)((s->size - at) * 8 / tags->duration_ms);
	return true;
}

//
// OGG
//

struct page {
	uint64_t at;
	uint64_t samples;		// played by the end of the page
	uint8_t sizes[255];
	size_t count;
	uint64_t content;
	uint64_t end;
};

static bool next_page(struct source *s, uint64_t at, struct page *p)
{
	uint8_t b[27];

	if (!source_read(s, at, b, sizeof(b)) || memcmp(b, "OggS", 5) != 0 || !b[26])
		return false;
	p->at = at;
	p->samples = get_le32(b + 6) | (uint64_t)get_le32(b + 10) << 32;
	p->count = b[26];
	p->content = at + sizeof(b) + p->count;
	p->end = p->content;
	if (!source_read(s, at + sizeof(b), p->sizes, p->count))
		return false;
	for (size_t i = 0; i < p->count; i++)
		p->end += p->sizes[i];
	return true;
}

// Reads the first `want` packets, one behind the other, into `out`. `starts` gets where each of them
// begins, and the end of the last.
static bool read_packets(struct source *s, struct buf *out, size_t *starts, size_t want, uint64_t *next)
{
	struct page p;
	uint64_t at = 0;
	size_t done = 0;

	starts[0] = 0;
	while (next_page(s, at, &p)) {
		uint64_t from = p.content;

		for (size_t i = 0; i < p.count; i++) {
			if (out->len + p.sizes[i] > MAX_PART || !source_add(s, from, p.sizes[i], out))
				return false;
			from += p.sizes[i];
			// 255 bytes: there is more of this packet.
			if (p.sizes[i] == 255)
				continue;
			starts[++done] = out->len;
			if (done == want) {
				*next = from;
				return true;
			}
		}
		at = p.end;
	}
	return false;
}

bool tags_ogg(struct tags *tags, struct source *s)
{
	struct buf b = { 0 };
	struct page page;
	struct page last;
	size_t starts[4] = { 0 };
	uint64_t at = 0;
	bool have_pages = next_page(s, 0, &page);
	const uint64_t before = have_pages ? page.samples : 0;

	const bool ok = have_pages && read_packets(s, &b, starts, 3, &at) && starts[1] >= 28 && memcmp(b.data, "\1vorbis", 7) == 0 &&
		starts[2] - starts[1] >= 7 && memcmp(b.data + starts[1], "\3vorbis", 7) == 0;

	if (!ok) {
		buf_free(&b);
		return false;
	}

	const uint32_t bitrate = get_le32(b.data + 20);
	struct source comment = source_memory(b.data + starts[1] + 7, starts[2] - starts[1] - 7);

	tags->sample_rate = get_le32(b.data + 12);
	tags->bitrate = bitrate <= INT32_MAX ? bitrate / 1000 : 0;
	vorbis_read(tags, &comment, 0, comment.size);
	buf_free(&b);

	// The sound begins on a new page.
	have_pages = false;
	while (next_page(s, at, &page)) {
		last = page;
		have_pages = true;
		at = page.end;
	}
	if (have_pages && last.end <= s->size && last.samples > before && last.samples - before <= UINT64_MAX / 2000)
		tags->duration_ms = tags_divide((last.samples - before) * 1000, tags->sample_rate);
	return true;
}
