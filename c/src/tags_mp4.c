// MP4 and M4A: a tree of atoms (ISO/IEC 14496-12, 14496-14, and Apple's QuickTime File Format), with
// the tags in moov/udta/meta/ilst.

#include <stdio.h>
#include <string.h>

#include "bytes.h"
#include "tags_read.h"

struct atom {
	char id[4];
	uint64_t len;		// with its header
	uint64_t at;		// its content
	uint64_t end;
};

// The atom at a place inside a larger one, which ends at `end`. False when there is none, or no way to
// know what follows. When it is longer than the larger one, either length can be the wrong one, so only the
// end of the file cuts it off.
static bool next_atom(struct source *s, uint64_t at, uint64_t end, struct atom *a)
{
	uint8_t b[16];

	if (at >= end || end - at < 8 || !source_read(s, at, b, 8))
		return false;
	for (size_t i = 4; i < 8; i++) {
		if ((b[i] < ' ' || b[i] > '~') && b[i] != 0xa9)
			return false;
	}
	memcpy(a->id, b + 4, 4);
	a->len = get_be32(b);
	a->at = at + 8;
	if (a->len == 0) {
		a->len = end - at;
	} else if (a->len == 1) {
		if (!source_read(s, at, b, 16))
			return false;
		a->len = (uint64_t)get_be32(b + 8) << 32 | get_be32(b + 12);
		a->at = at + 16;
	}
	if (a->len < a->at - at)
		return false;
	a->end = a->len > s->size - at ? s->size : at + a->len;
	return true;
}

static bool is(const struct atom *a, const char *id)
{
	return memcmp(a->id, id, 4) == 0;
}

static bool find(struct source *s, uint64_t at, uint64_t end, const char *id, struct atom *a)
{
	for (; next_atom(s, at, end, a); at = a->end) {
		if (is(a, id))
			return true;
	}
	return false;
}

//
// Tags
//

#define TYPE_BINARY 0
#define TYPE_UTF8 1
#define TYPE_UTF16 2
#define TYPE_GIF 12
#define TYPE_JPEG 13
#define TYPE_PNG 14
#define TYPE_SIGNED 21
#define TYPE_UNSIGNED 22
#define TYPE_BMP 27

static const struct {
	const char *key;
	enum tag_text kind;
} items[] = {
	{ "\xa9" "nam", TAG_TITLE },
	{ "\xa9" "ART", TAG_ARTIST },
	{ "\xa9" "alb", TAG_ALBUM },
	{ "\xa9" "gen", TAG_GENRE },
	{ "\xa9" "cmt", TAG_COMMENT },
	{ "aART", TAG_ALBUM_ARTIST },
	{ "\xa9" "wrt", TAG_COMPOSER },
	{ "\xa9" "grp", TAG_GROUPING },
	{ "\xa9" "day", TAG_DATE },
	{ "com.apple.iTunes:LABEL", TAG_LABEL },
	{ "com.apple.iTunes:REMIXER", TAG_REMIXER },
	{ "com.apple.iTunes:LYRICIST", TAG_LYRICIST },
	{ "com.apple.iTunes:SUBTITLE", TAG_MIX_NAME },
	{ "com.apple.iTunes:BPM", TAG_BPM },
	{ "com.apple.iTunes:initialkey", TAG_KEY },
};

// The value of an item. An item can have more of them; those must be good as well, or none counts.
struct value {
	bool found;
	uint32_t type;
	struct buf data;
};

static bool read_values(struct source *s, uint64_t at, uint64_t end, struct value *v)
{
	struct atom a;

	for (; next_atom(s, at, end, &a) && a.len >= 16; at = a.end) {
		struct buf data = { 0 };
		uint32_t type;

		// The first byte of the type is for types that are not known.
		if (!is(&a, "data") || a.len == 16 || !source_be32(s, a.at, &type) || type >> 24)
			continue;
		if (a.end > end)
			a.end = end;
		if (!source_add(s, a.at + 8, a.end - a.at - 8, &data)) {
			v->data.failed |= data.failed;
			buf_free(&data);
			return false;
		}
		if (type == TYPE_UTF8 && !tags_utf8(tags_text(&data))) {
			buf_free(&data);
			return false;
		}
		if (v->found) {
			buf_free(&data);
		} else {
			v->found = true;
			v->type = type;
			v->data = data;
		}
	}
	return v->found;
}

static void give_value(struct tags *tags, enum tag_text kind, const struct value *v)
{
	if (v->type == TYPE_UTF8) {
		tags_give(tags, kind, tags_cut(tags_text(&v->data)));
	} else if (v->type == TYPE_UTF16) {
		struct buf b = { 0 };

		buf_add_utf16_lossy(&b, v->data.data, v->data.len / 2, true);
		tags_give(tags, kind, tags_cut(tags_text(&b)));
		if (b.failed)
			tags->texts[0].failed = true;
		buf_free(&b);
	}
}

// Which one of how many, as two numbers of 16 bits.
static void give_number(struct tags *tags, enum tag_text kind, const struct value *v)
{
	char text[8];

	if (v->type == TYPE_BINARY && v->data.len >= 6 && get_be16(v->data.data + 2)) {
		const int n = snprintf(text, sizeof(text), "%u", (unsigned)get_be16(v->data.data + 2));

		tags_give(tags, kind, (struct text){ text, (size_t)n });
	}
}

// A number of 1 to 4 bytes. 0 when it is something else, or below 0.
static uint32_t whole_number(const struct value *v)
{
	uint32_t n = 0;

	if ((v->type != TYPE_BINARY && v->type != TYPE_SIGNED && v->type != TYPE_UNSIGNED) || !v->data.len || v->data.len > 4)
		return 0;
	if (v->type == TYPE_SIGNED && v->data.data[0] & 0x80)
		return 0;
	for (size_t i = 0; i < v->data.len; i++)
		n = n << 8 | v->data.data[i];
	return n;
}

// One of the two names that an item called "----" has before its values.
static bool read_name(struct source *s, uint64_t *at, uint64_t end, const char *id, struct buf *key)
{
	struct atom a;
	struct buf name = { 0 };

	if (!next_atom(s, *at, end, &a) || !is(&a, id) || a.end - a.at < 4 || a.end - a.at > 1024 || !source_add(s, a.at + 4, a.end - a.at - 4, &name)) {
		buf_free(&name);
		return false;
	}

	const struct text t = tags_cut(tags_text(&name));

	buf_add(key, t.s, t.len);
	buf_free(&name);
	*at = a.end;
	return !key->failed;
}

static void read_item(struct tags *tags, struct source *s, const struct atom *item, struct value *old_genre, bool *genre, uint32_t *tempo)
{
	struct value v = { 0 };
	struct buf key = { 0 };
	uint64_t at = item->at;
	bool ok = true;

	if (is(item, "----")) {
		ok = read_name(s, &at, item->end, "mean", &key);
		buf_add_u8(&key, ':');
		ok = ok && read_name(s, &at, item->end, "name", &key);
	} else {
		buf_add(&key, item->id, 4);
	}
	if (ok && read_values(s, at, item->end, &v)) {
		if (is(item, "covr")) {
			if (v.type == TYPE_BINARY || (v.type >= TYPE_GIF && v.type <= TYPE_PNG) || v.type == TYPE_BMP)
				tags_give_picture(tags, v.data.data, v.data.len, v.type == TYPE_PNG);
		} else if (is(item, "trkn")) {
			give_number(tags, TAG_TRACK, &v);
		} else if (is(item, "disk")) {
			give_number(tags, TAG_DISC, &v);
		} else if (is(item, "tmpo") && !*tempo) {
			*tempo = whole_number(&v);
		} else if (is(item, "gnre") && !old_genre->found) {
			*old_genre = v;
			memset(&v, 0, sizeof(v));
		}
		*genre |= is(item, "\xa9" "gen");
		for (size_t i = 0; i < sizeof(items) / sizeof(*items); i++) {
			if (tags_same_key(tags_text(&key), (struct text){ items[i].key, strlen(items[i].key) }))
				give_value(tags, items[i].kind, &v);
		}
	}
	if (v.data.failed || key.failed)
		tags->texts[0].failed = true;
	buf_free(&v.data);
	buf_free(&key);
}

static bool is_part(const struct atom *a)
{
	return is(a, "data") || is(a, "mean") || is(a, "name");
}

// Where an item really ends. When its length is wrong, that of the atoms inside it can still be right:
// then another item, or the end of the list, is directly behind them.
static uint64_t item_end(struct source *s, const struct atom *item, uint64_t end)
{
	uint64_t at = item->at;
	struct atom a;

	while (at != item->end && next_atom(s, at, end, &a) && is_part(&a) && a.len <= end - at)
		at = a.end;
	if (at == item->end || at == item->at)
		return item->end;
	return at == end || next_atom(s, at, end, &a) ? at : item->end;
}

static void read_tags(struct tags *tags, struct source *s, const struct atom *udta)
{
	struct atom meta;
	struct atom list;
	struct atom item;
	struct value old_genre = { 0 };
	bool genre = false;
	uint32_t tempo = 0;
	uint32_t word;

	if (!find(s, udta->at, udta->end, "meta", &meta))
		return;
	// After a version and flags; some programs leave these out.
	if (!source_be32(s, meta.at + 4, &word))
		return;
	if (word != 0x68646c72 && word != 0x696c7374 && word != 0x6d686472 && word != 0x63747279 && word != 0x6c616e67)
		meta.at += 4;		// not hdlr, ilst, mhdr, ctry or lang
	if (!find(s, meta.at, meta.end, "ilst", &list))
		return;
	for (uint64_t at = list.at; next_atom(s, at, list.end, &item); at = item.end) {
		item.end = item_end(s, &item, list.end);
		read_item(tags, s, &item, &old_genre, &genre, &tempo);
	}
	// A tempo without decimals; an item with the exact one goes before it.
	if (tempo && !tags->texts[TAG_BPM].len) {
		char text[16];
		const int n = snprintf(text, sizeof(text), "%u", (unsigned)tempo);

		tags_set(tags, TAG_BPM, (struct text){ text, (size_t)n });
	}
	// A genre by its number in the list of ID3v1, from 1.
	if (old_genre.found && !genre && old_genre.data.len >= 2 && old_genre.data.data[1]) {
		const struct text name = tags_genre(old_genre.data.data[1] - 1u);

		if (name.len)
			tags_give(tags, TAG_GENRE, name);
	}
	buf_free(&old_genre.data);
}

//
// Sound
//

struct sound {
	bool found;
	uint32_t scale;			// units of time in a second
	uint64_t duration;
	bool even;				// each sample lasts one unit
	bool has_times;
};

// Descriptors of MPEG-4 have a tag, and a length in 1 to 4 bytes.
static bool descriptor(struct source *s, uint64_t *at, uint8_t want)
{
	uint8_t tag;
	uint8_t c = 0x80;

	if (!source_u8(s, (*at)++, &tag))
		return false;
	for (int i = 0; i < 4 && c & 0x80; i++) {
		if (!source_u8(s, (*at)++, &c))
			return false;
	}
	return tag == want;
}

// The settings of the decoder: the kind of sound, and an index for the sample rate, or that itself.
static void read_decoder(struct tags *tags, struct source *s, uint64_t at)
{
	static const uint32_t rates[15] = { 96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350 };
	uint8_t b[5];
	unsigned index;
	uint32_t v;

	if (!source_read(s, at, b, 2))
		return;

	const bool more = b[0] >> 3 == 31;

	index = more ? b[1] >> 1 & 15u : (b[0] & 7u) << 1 | b[1] >> 7;
	if (index < 15) {
		tags->sample_rate = rates[index];
	} else if (source_read(s, at, b, sizeof(b))) {
		// The 24 bits behind these 9 or 15 bits.
		v = get_be32(b + 1);
		v = more ? v >> 1 & 0xffffff : v >> 7 & 0xffffff;
		if (v)
			tags->sample_rate = v;
	}
}

static void read_aac(struct tags *tags, struct source *s, const struct atom *entry, uint64_t end)
{
	struct atom a;
	uint64_t at;
	uint32_t v;

	if (source_be32(s, entry->at + 22, &v))
		tags->sample_rate = v;
	if (!next_atom(s, entry->at + 28, end, &a) || !is(&a, "esds") || !source_be32(s, a.at, &v) || v)
		return;
	at = a.at + 4;
	if (!descriptor(s, &at, 3))
		return;
	at += 3;
	if (!descriptor(s, &at, 4))
		return;
	// The codec, the size of its buffer and the highest bitrate are before the average one.
	if (source_be32(s, at + 9, &v))
		tags->bitrate = v / 1000;
	at += 13;
	if (descriptor(s, &at, 5))
		read_decoder(tags, s, at);
}

static void read_alac(struct tags *tags, struct source *s, const struct atom *entry, uint64_t end)
{
	struct atom a;
	uint8_t b[28];

	if (!next_atom(s, entry->at + 28, end, &a) || !is(&a, "alac") || !source_read(s, a.at, b, sizeof(b)))
		return;
	tags->bit_depth = b[9];
	tags->bitrate = get_be32(b + 20) / 1000;
	tags->sample_rate = get_be32(b + 24);
}

static void read_flac(struct tags *tags, struct source *s, const struct atom *entry, uint64_t end)
{
	struct flac_info info;
	struct atom a;
	uint32_t v;

	if (!source_be32(s, entry->at + 16, &v))
		return;
	tags->bit_depth = v & 0xff;
	if (source_be32(s, entry->at + 24, &v))
		tags->sample_rate = v >> 16;
	if (next_atom(s, entry->at + 28, end, &a) && is(&a, "dfLa") && a.end - a.at >= 26 && flac_info_read(&info, s, a.at + 8)) {
		tags->sample_rate = info.sample_rate;
		tags->bit_depth = info.bit_depth;
	}
}

static void read_media(struct tags *tags, struct source *s, const struct atom *mdia, struct sound *sound)
{
	struct atom a;
	struct atom table;
	struct atom entry;
	uint8_t b[36];
	uint32_t v;

	// Is this what is heard?
	if (!find(s, mdia->at, mdia->end, "hdlr", &a) || !source_read(s, a.at + 8, b, 4) || memcmp(b, "soun", 4) != 0)
		return;
	if (!find(s, mdia->at, mdia->end, "mdhd", &a) || !source_read(s, a.at, b, 20))
		return;
	sound->found = true;
	if (b[0] == 1) {
		if (!source_read(s, a.at, b, 32))
			return;
		sound->scale = get_be32(b + 20);
		sound->duration = (uint64_t)get_be32(b + 24) << 32 | get_be32(b + 28);
	} else {
		sound->scale = get_be32(b + 12);
		sound->duration = get_be32(b + 16);
	}
	if (sound->duration > UINT64_MAX / 2000)
		sound->duration = 0;

	if (!find(s, mdia->at, mdia->end, "minf", &a) || !find(s, a.at, a.end, "stbl", &table))
		return;
	if (find(s, table.at, table.end, "stts", &a) && source_read(s, a.at, b, 16)) {
		sound->has_times = true;
		sound->even = get_be32(b + 4) == 1 && get_be32(b + 12) == 1;
	}
	if (!find(s, table.at, table.end, "stsd", &a) || !source_be32(s, a.at + 4, &v))
		return;
	for (uint64_t at = a.at + 8; v > 0 && next_atom(s, at, a.end, &entry); v--, at = entry.end) {
		if (is(&entry, "mp4a"))
			read_aac(tags, s, &entry, a.end);
		else if (is(&entry, "alac"))
			read_alac(tags, s, &entry, a.end);
		else if (is(&entry, "fLaC"))
			read_flac(tags, s, &entry, a.end);
		else
			continue;
		break;
	}
}

// a * b / c, of which the result has to fit in 32 bits.
static uint32_t share(uint64_t a, uint32_t b, uint64_t c)
{
	if (c > UINT32_MAX)
		return (uint32_t)((double)a / (double)c * (double)b);
	return (uint32_t)(a / c * b + a % c * b / c);
}

static void measure(struct tags *tags, struct source *s, const struct sound *sound)
{
	struct atom data;
	uint64_t bits;

	tags->duration_ms = tags_divide(sound->duration * 1000, sound->scale);
	if (!sound->duration || !find(s, 0, s->size, "mdat", &data))
		return;
	// A file that lost its end: what it says itself is as good.
	if (tags->bitrate && data.len > data.end - data.at + 16)
		return;
	bits = (data.len - 8) * 8;
	if (sound->has_times && !sound->even)
		tags->bitrate = share(bits, sound->scale, sound->duration) / 1000;
	if (!tags->bitrate && tags->duration_ms)
		tags->bitrate = (uint32_t)(bits / tags->duration_ms);
}

bool tags_mp4(struct tags *tags, struct source *s)
{
	struct sound sound = { 0 };
	struct atom moov;
	struct atom a;
	struct atom b;

	if (!next_atom(s, 0, s->size, &a) || !is(&a, "ftyp") || a.len < 12 || !find(s, a.end, s->size, "moov", &moov))
		return false;
	for (uint64_t at = moov.at; next_atom(s, at, moov.end, &a); at = a.end) {
		if (is(&a, "udta")) {
			read_tags(tags, s, &a);
		} else if (is(&a, "trak") && find(s, a.at, a.end, "mdia", &b)) {
			if (!sound.found)
				read_media(tags, s, &b, &sound);
			// The tags can be with the track, too.
			while (next_atom(s, b.end, a.end, &b)) {
				if (is(&b, "udta"))
					read_tags(tags, s, &b);
			}
		}
	}
	if (sound.found)
		measure(tags, s, &sound);
	return true;
}
