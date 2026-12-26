// MP3 (ISO/IEC 11172-3 and 13818-3, with the Xing, Info and VBRI headers), AAC in ADTS frames, and the
// APE tags that some MP3 files have.

#include <string.h>

#include "bytes.h"
#include "tags_read.h"

// How far an ID3v2 tag that is not at the start is looked for.
#define JUNK 1024

#define ID3_OLD 128

//
// APE tags: https://wiki.hydrogenaud.io/index.php?title=APEv2_specification
//

#define APE_HEADER 32

static const struct {
	const char *key;
	enum tag_text kind;
} ape_keys[] = {
	{ "Title", TAG_TITLE },
	{ "Artist", TAG_ARTIST },
	{ "Album", TAG_ALBUM },
	{ "Genre", TAG_GENRE },
	{ "Comment", TAG_COMMENT },
	{ "Album Artist", TAG_ALBUM_ARTIST },
	{ "ALBUMARTIST", TAG_ALBUM_ARTIST },
	{ "Label", TAG_LABEL },
	{ "MixArtist", TAG_REMIXER },
	{ "Composer", TAG_COMPOSER },
	{ "Lyricist", TAG_LYRICIST },
	{ "Grouping", TAG_GROUPING },
	{ "Subtitle", TAG_MIX_NAME },
	{ "Year", TAG_YEAR },
	{ "Track", TAG_TRACK },
	{ "Disc", TAG_DISC },
};

struct ape {
	uint64_t items;		// where they begin
	uint64_t start;		// the first and the last byte of the tag
	uint64_t end;
	uint32_t count;
};

// The header, which is also at the end of the tag as its footer.
static bool ape_find(struct source *s, uint64_t at, bool footer, struct ape *ape)
{
	uint8_t b[APE_HEADER];
	uint64_t size;

	if (!source_read(s, at, b, sizeof(b)) || memcmp(b, "APETAGEX", 8) != 0)
		return false;
	// The items and the footer.
	size = get_le32(b + 12);
	if (size < APE_HEADER)
		return false;
	ape->count = get_le32(b + 16);
	if (footer) {
		const uint64_t header = get_le32(b + 8) == 2000 ? APE_HEADER : 0;

		ape->end = at + APE_HEADER;
		if (size + header > ape->end)
			return false;
		ape->items = ape->end - size;
		ape->start = ape->items - header;
	} else {
		ape->start = at;
		ape->items = at + APE_HEADER;
		ape->end = ape->items + size;
	}
	return true;
}

static void ape_text(struct tags *tags, struct text key, bool is_text, struct text value)
{
	for (size_t i = 0; i < sizeof(ape_keys) / sizeof(*ape_keys); i++) {
		if (!tags_same_key(key, (struct text){ ape_keys[i].key, strlen(ape_keys[i].key) }))
			continue;
		if (ape_keys[i].kind == TAG_TRACK || ape_keys[i].kind == TAG_DISC) {
			const char *slash = value.len ? memchr(value.s, '/', value.len) : NULL;

			if (slash)
				value.len = (size_t)(slash - value.s);
		}
		if (!is_text || !tags_utf8(value))
			value.len = 0;
		// The last item with a key counts.
		tags_set(tags, ape_keys[i].kind, value);
	}
}

static void ape_read(struct tags *tags, struct source *s, const struct ape *ape)
{
	uint64_t at = ape->items;

	tags_clear(tags);
	for (uint32_t i = 0; i < ape->count && at < ape->end; i++) {
		struct buf value = { 0 };
		char key[256];
		uint32_t len;
		uint32_t flags;
		size_t n = 0;

		if (!source_le32(s, at, &len) || !source_le32(s, at + 4, &flags) || len > ape->end - at)
			return;
		at += 8;
		while (n < sizeof(key) && source_read(s, at + n, &key[n], 1) && key[n] != '\0')
			n++;
		if (n == sizeof(key) || at + n >= s->size)
			return;
		at += n + 1;
		// Pictures and the like are not read.
		if (len && len <= 1 << 20 && source_add(s, at, len, &value))
			ape_text(tags, (struct text){ key, n }, (flags >> 1 & 3) == 0, tags_cut(tags_text(&value)));
		buf_free(&value);
		at += len;
	}
}

//
// Frames of MP3
//

// What has to be the same in all frames: version, layer and sample rate.
#define SAME_MP3 0xfffe0c00u

struct frame {
	uint32_t word;			// the header
	uint32_t sample_rate;
	uint32_t bitrate;		// kbit/s
	uint32_t samples;
	uint32_t side;			// length of the header and the side information
	uint32_t len;
};

static bool mp3_frame(uint32_t word, struct frame *f)
{
	// [version 1, or 2 and 2.5][layer 1 to 3]
	static const uint16_t bitrates[2][3][16] = {
		{
			{ 0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0 },
			{ 0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0 },
			{ 0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0 },
		},
		{
			{ 0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0 },
			{ 0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0 },
			{ 0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0 },
		},
	};
	static const uint16_t rates[3] = { 44100, 48000, 32000 };
	const unsigned version = word >> 19 & 3;	// 0: 2.5, 2: 2, 3: 1
	const unsigned layer = 4 - (word >> 17 & 3);
	const unsigned rate = word >> 10 & 3;
	const bool old = version != 3;

	memset(f, 0, sizeof(*f));
	if (word >> 21 != 0x7ff || version == 1 || layer == 4 || rate == 3)
		return false;
	f->word = word;
	f->bitrate = bitrates[old][layer - 1][word >> 12 & 15];
	if (!f->bitrate)
		return false;
	f->sample_rate = (uint32_t)rates[rate] >> (version == 3 ? 0 : version == 2 ? 1 : 2);
	f->samples = layer == 1 ? 384 : layer == 3 && old ? 576 : 1152;
	// One channel needs less.
	f->side = 4 + ((word >> 6 & 3) == 3 ? (old ? 9u : 17u) : (old ? 17u : 32u));
	f->len = f->samples * f->bitrate * 125 / f->sample_rate;
	if (word >> 9 & 1)
		f->len += layer == 1 ? 4 : 1;
	return true;
}

// The next two bytes that can begin a frame: eleven bits that are 1.
static bool find_sync(struct source *s, uint64_t *at)
{
	uint8_t a;
	uint8_t b;

	if (!source_u8(s, *at, &a))
		return false;
	for (uint64_t i = *at + 1; source_u8(s, i, &b); i++) {
		if (a == 0xff && b >= 0xe0) {
			*at = i - 1;
			return true;
		}
		a = b;
	}
	return false;
}

// The first frame from `at` that has another one like it behind it.
static bool find_mp3(struct source *s, uint64_t *at, struct frame *f)
{
	while (find_sync(s, at)) {
		uint32_t word;
		uint32_t next;

		if (!source_be32(s, *at, &word))
			return false;
		if (!mp3_frame(word, f)) {
			*at += 4;
			continue;
		}
		if (!source_be32(s, *at + (f->len < 4 ? 4 : f->len), &next))
			return false;
		if ((next & SAME_MP3) == (word & SAME_MP3))
			return true;
		*at += f->len < 4 ? 4 : f->len;
	}
	return false;
}

// The last frame that is like `first`, before `end`.
static bool find_last(struct source *s, uint64_t end, const struct frame *first, uint64_t *at, struct frame *f)
{
	uint8_t next = 0;

	for (uint64_t i = end; i-- > 0;) {
		uint32_t word;
		uint8_t c;

		if (!source_u8(s, i, &c))
			return false;
		if (c == 0xff && next >= 0xe0 && i + 4 <= end && source_be32(s, i, &word) && mp3_frame(word, f) &&
			(word & SAME_MP3) == (first->word & SAME_MP3)) {
			*at = i;
			return true;
		}
		next = c;
	}
	return false;
}

static void mp3_sound(struct tags *tags, struct source *s, uint64_t start, const struct frame *first, uint64_t end)
{
	uint8_t b[32] = { 0 };
	uint32_t frames = 0;
	uint32_t bytes = 0;
	struct frame last;
	uint64_t at;

	tags->sample_rate = first->sample_rate;
	if (source_read(s, start + first->side, b, sizeof(b))) {
		if ((memcmp(b, "Xing", 4) == 0 || memcmp(b, "Info", 4) == 0) && (b[7] & 3) == 3) {
			frames = get_be32(b + 8);
			bytes = get_be32(b + 12);
		} else if (memcmp(b, "VBRI", 4) == 0) {
			bytes = get_be32(b + 10);
			frames = get_be32(b + 14);
		}
	}
	if (frames && bytes) {
		tags->duration_ms = tags_divide((uint64_t)first->samples * 1000 * frames, first->sample_rate);
		if (tags->duration_ms)
			tags->bitrate = (uint32_t)((uint64_t)bytes * 8 / tags->duration_ms);
		return;
	}
	// The same bitrate everywhere, as far as is known.
	if (memcmp(b, "Info", 4) == 0 && (b[7] & 3) == 3)
		tags->bitrate = first->bitrate;
	if (!find_last(s, end, first, &at, &last) || at + last.len < start)
		return;
	tags->bitrate = first->bitrate;
	tags->duration_ms = tags_divide((at + last.len - start) * 8, first->bitrate);
}

//
// MP3
//

// An ID3v2 tag behind something that does not belong there.
static bool find_id3(struct source *s, uint64_t end, struct id3_header *h)
{
	char b[3];

	if (end > JUNK)
		end = JUNK;
	for (uint64_t at = 0; at + sizeof(b) <= end; at++) {
		if (source_read(s, at, b, sizeof(b)) && memcmp(b, "ID3", 3) == 0)
			return id3_header_read(s, at, h);
	}
	return false;
}

static uint64_t behind(const struct id3_header *h, struct source *s)
{
	uint8_t b[3];

	// The footer, which some tags have.
	if (h->version == 4 && source_read(s, h->end, b, sizeof(b)) && memcmp(b, "3DI", 3) == 0)
		return h->end + 10;
	return h->end;
}

static uint64_t skip_zeros(struct source *s)
{
	uint64_t at = 0;
	uint8_t c;

	while (source_u8(s, at, &c) && c == 0)
		at++;
	return at;
}

// The ID3v2 tags count if there are any, then ID3v1, then APE.
static void choose(struct tags *tags, struct id3 *id3, struct tags *old, struct tags *ape)
{
	if (id3->found)
		id3_give(id3, tags);
	else if (old->found)
		tags_move(tags, old);
	else
		tags_move(tags, ape);
	tags->found &= (1u << TAG_TEXTS) - 1;
	id3_free(id3);
	tags_free(old);
	tags_free(ape);
}

bool tags_mpeg(struct tags *tags, struct source *s)
{
	struct tags old = { 0 };
	struct tags ape = { 0 };
	struct id3 id3 = { 0 };
	struct id3_header h;
	struct ape where;
	struct frame first;
	uint64_t at = skip_zeros(s);
	uint64_t end = s->size;
	bool sound;

	for (;;) {
		if (id3_header_read(s, at, &h)) {
			id3_read(&id3, s, &h);
			at = behind(&h, s);
		} else if (ape_find(s, at, false, &where)) {
			ape_read(&ape, s, &where);
			at = where.end;
		} else {
			break;
		}
	}
	sound = find_mp3(s, &at, &first);
	if (!id3.found && at > 0 && find_id3(s, at, &h))
		id3_read(&id3, s, &h);
	if (id3_old_read(&old, s)) {
		end -= ID3_OLD;
		// An empty tag is one as well.
		old.found |= 1u << TAG_TEXTS;
	}
	if (end >= APE_HEADER && ape_find(s, end - APE_HEADER, true, &where)) {
		ape_read(&ape, s, &where);
		end = where.start;
	}
	if (sound)
		mp3_sound(tags, s, at, &first, end);

	const bool any = sound || id3.found || old.found || ape.found;

	choose(tags, &id3, &old, &ape);
	return any;
}

//
// AAC: https://wiki.multimedia.cx/index.php?title=ADTS
//

// All but what differs from frame to frame.
#define SAME_AAC 0xffffffe0u

static bool aac_frame(struct source *s, uint64_t at, struct frame *f)
{
	static const uint32_t rates[16] = { 96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350 };
	uint8_t b[7];

	memset(f, 0, sizeof(*f));
	if (!source_read(s, at, b, sizeof(b)) || (b[2] >> 2 & 15) == 15)
		return false;
	f->word = get_be32(b);
	f->sample_rate = rates[b[2] >> 2 & 15];
	f->side = b[1] & 1 ? 7 : 9;
	f->len = (uint32_t)(b[3] & 3) << 11 | (uint32_t)b[4] << 3 | b[5] >> 5;
	f->bitrate = f->len * f->sample_rate / 1024 * 8 / 1024;
	return true;
}

static bool find_aac(struct source *s, uint64_t *at, struct frame *f)
{
	while (find_sync(s, at)) {
		uint32_t next;

		if (!aac_frame(s, *at, f)) {
			*at += 7;
			continue;
		}
		if (!source_be32(s, *at + (f->len < f->side ? f->side : f->len), &next))
			return false;
		if ((next & SAME_AAC) == (f->word & SAME_AAC))
			return true;
		*at += f->len < f->side ? f->side : f->len;
	}
	return false;
}

bool tags_aac(struct tags *tags, struct source *s)
{
	struct tags old = { 0 };
	struct tags none = { 0 };
	struct id3 id3 = { 0 };
	struct id3_header h;
	struct frame first;
	uint64_t at = skip_zeros(s);
	uint64_t len = s->size;
	bool sound;

	while (id3_header_read(s, at, &h)) {
		const uint64_t end = behind(&h, s);

		id3_read(&id3, s, &h);
		len -= end - at - 10 < len ? end - at - 10 : len;
		at = end;
	}
	sound = find_aac(s, &at, &first);
	if (id3_old_read(&old, s)) {
		len -= ID3_OLD < len ? ID3_OLD : len;
		old.found |= 1u << TAG_TEXTS;
	}
	if (sound) {
		uint64_t sum = first.bitrate;
		uint64_t count = 1;
		struct frame f;

		// The bitrate is the average of all frames.
		at += first.side;
		while (find_aac(s, &at, &f)) {
			sum += f.bitrate;
			count++;
			at += f.len < f.side ? f.side : f.len;
		}
		tags->sample_rate = first.sample_rate;
		tags->bitrate = (uint32_t)(sum / count);
		if (tags->bitrate)
			tags->duration_ms = len * 8 / tags->bitrate;
	}

	const bool any = sound || id3.found || old.found;

	choose(tags, &id3, &old, &none);
	return any;
}
