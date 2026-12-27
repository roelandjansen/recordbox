// WAV and AIFF: files made of chunks, with the tags in some of them.
// https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html and .../AIFF/AIFF.html

#include <string.h>

#include "bytes.h"
#include "tags_read.h"

struct chunk {
	char id[4];
	uint32_t len;
	uint64_t at;
	uint64_t next;
};

static bool next_chunk(struct source *s, uint64_t at, bool big_endian, struct chunk *c)
{
	uint8_t b[8];

	if (!source_read(s, at, b, sizeof(b)))
		return false;
	memcpy(c->id, b, 4);
	c->len = big_endian ? get_be32(b + 4) : get_le32(b + 4);
	c->at = at + 8;
	// Each of them begins at an even place.
	c->next = c->at + c->len + c->len % 2;
	return true;
}

static bool is(const struct chunk *c, const char *id)
{
	return memcmp(c->id, id, 4) == 0;
}

static void read_id3(struct id3 *id3, struct source *s, const struct chunk *c)
{
	struct id3_header h;

	if (id3_header_read(s, c->at, &h)) {
		if (h.end > c->at + c->len)
			h.end = c->at + c->len;
		if (h.frames > h.end)
			h.frames = h.end;
		id3_read(id3, s, &h);
	}
}

// ID3v2 is what counts if it is there.
static void choose(struct tags *tags, struct id3 *id3, struct tags *own)
{
	if (id3->found)
		id3_give(id3, tags);
	else
		tags_move(tags, own);
	id3_free(id3);
	tags_free(own);
}

//
// WAV
//

#define FORMAT_PCM 1
#define FORMAT_FLOAT 3
#define FORMAT_EXTENSIBLE 0xfffe

static const struct {
	char id[5];
	enum tag_text kind;
} infos[] = {
	{ "INAM", TAG_TITLE },
	{ "IART", TAG_ARTIST },
	{ "IPRD", TAG_ALBUM },
	{ "IGNR", TAG_GENRE },
	{ "ICMT", TAG_COMMENT },
	{ "IMUS", TAG_COMPOSER },
	{ "ICRD", TAG_DATE },
	{ "IPRT", TAG_TRACK },
	{ "ITRK", TAG_TRACK },
};

static void read_info(struct tags *tags, struct source *s, uint64_t at, uint64_t end)
{
	struct chunk c;

	for (; at < end && next_chunk(s, at, false, &c); at = c.next) {
		struct buf b = { 0 };

		if (source_add(s, c.at, c.len, &b) && tags_utf8(tags_text(&b))) {
			struct text t = tags_cut(tags_text(&b));

			while (t.len && t.s[0] == '\0') {
				t.s++;
				t.len--;
			}
			for (size_t i = 0; i < sizeof(infos) / sizeof(*infos); i++) {
				if (is(&c, infos[i].id))
					tags_give(tags, infos[i].kind, t);
			}
		}
		if (b.failed)
			tags->texts[0].failed = true;
		buf_free(&b);
	}
}

static void wav_sound(struct tags *tags, const uint8_t *format, size_t len, uint32_t samples, uint32_t bytes)
{
	const uint16_t channels = get_le16(format + 2) & 0xff;
	const uint32_t rate = get_le32(format + 4);
	const uint32_t bytes_per_second = get_le32(format + 8);
	const uint16_t align = get_le16(format + 12);
	const uint16_t bits = get_le16(format + 14);
	uint16_t kind = get_le16(format);
	uint16_t depth = bits;

	if (kind == FORMAT_EXTENSIBLE && len >= 26) {
		kind = get_le16(format + 24);
		if (get_le16(format + 18))
			depth = get_le16(format + 18);
	}
	if (!depth && channels)
		depth = (uint16_t)(align / channels * 8);
	if (channels && bits >= 8 && (!samples || kind == FORMAT_PCM || kind == FORMAT_FLOAT))
		samples = bytes / ((uint32_t)channels * (bits / 8));

	tags->sample_rate = rate;
	tags->bit_depth = depth & 0xff;
	tags->bitrate = (uint32_t)tags_divide((uint64_t)bytes_per_second * 8, 1000);
	if (rate && samples) {
		tags->duration_ms = tags_divide((uint64_t)samples * 1000, rate);
		if (!tags->bitrate)
			tags->bitrate = (uint32_t)tags_divide((uint64_t)bytes * 8, tags->duration_ms);
	} else {
		tags->duration_ms = tags_divide((uint64_t)bytes * 1000, bytes_per_second);
	}
}

bool tags_wav(struct tags *tags, struct source *s)
{
	struct tags own = { 0 };
	struct id3 id3 = { 0 };
	struct chunk c = { 0 };
	uint8_t head[12];
	uint8_t format[40] = { 0 };
	size_t format_len = 0;
	uint32_t samples = 0;
	uint32_t bytes = 0;

	if (!source_read(s, 0, head, sizeof(head)) || memcmp(head, "RIFF", 4) != 0 || memcmp(head + 8, "WAVE", 4) != 0)
		return false;
	for (uint64_t at = sizeof(head); next_chunk(s, at, false, &c); at = c.next) {
		if (is(&c, "fmt ") && !format_len && c.len >= 16) {
			format_len = c.len < sizeof(format) ? c.len : sizeof(format);
			if (!source_read(s, c.at, format, format_len))
				format_len = 0;
		} else if (is(&c, "fact") && !samples) {
			source_le32(s, c.at, &samples);
			// It has nothing else, also when it says so.
			if (c.len > 64)
				c.next = c.at + 4;
		} else if (is(&c, "data") && !bytes) {
			bytes = c.len;
		} else if (is(&c, "LIST") && c.len >= 4) {
			char kind[4];

			if (source_read(s, c.at, kind, sizeof(kind)) && memcmp(kind, "INFO", 4) == 0)
				read_info(&own, s, c.at + 4, c.at + c.len);
		} else if (is(&c, "ID3 ") || is(&c, "id3 ")) {
			read_id3(&id3, s, &c);
		}
	}
	if (format_len && bytes)
		wav_sound(tags, format, format_len, samples, bytes);
	choose(tags, &id3, &own);
	return true;
}

//
// AIFF
//

// A sample rate as an 80-bit number: sign, exponent, and 64 bits of which the first is before the point.
static uint32_t read_rate(const uint8_t *p)
{
	const unsigned exponent = get_be16(p);
	const uint64_t bits = (uint64_t)get_be32(p + 2) << 32 | get_be32(p + 6);

	// Below 1/2, or negative.
	if (exponent < 16382 || exponent >= 0x8000)
		return 0;
	if (exponent == 16382)
		return 1;
	if (exponent > 16383 + 31)
		return UINT32_MAX;

	const unsigned shift = 63 - (exponent - 16383);
	const uint64_t whole = (bits >> shift) + (bits >> (shift - 1) & 1);

	return whole > UINT32_MAX ? UINT32_MAX : (uint32_t)whole;
}

static void give_text(struct tags *tags, enum tag_text kind, struct source *s, uint64_t at, uint32_t len)
{
	struct buf b = { 0 };
	struct buf text = { 0 };

	if (source_add(s, at, len, &b)) {
		if (tags_utf8(tags_text(&b))) {
			tags_give(tags, kind, tags_cut(tags_text(&b)));
		} else {
			for (size_t i = 0; i < b.len; i++)
				buf_add_codepoint(&text, b.data[i]);
			tags_give(tags, kind, tags_cut(tags_text(&text)));
		}
	}
	if (b.failed || text.failed)
		tags->texts[0].failed = true;
	buf_free(&b);
	buf_free(&text);
}

static void aiff_sound(struct tags *tags, const uint8_t *format, uint32_t bytes)
{
	const uint32_t samples = get_be32(format + 2);

	tags->sample_rate = read_rate(format + 8);
	tags->bit_depth = format[7];
	if (tags->sample_rate && samples) {
		const double ms = (double)samples * 1000.0 / (double)tags->sample_rate;
		const double bitrate = (double)bytes * 8.0 / ms + 0.5;

		tags->duration_ms = (uint64_t)ms;
		tags->bitrate = bitrate < (double)UINT32_MAX ? (uint32_t)bitrate : UINT32_MAX;
	}
}

bool tags_aiff(struct tags *tags, struct source *s)
{
	struct tags own = { 0 };
	struct id3 id3 = { 0 };
	struct chunk c = { 0 };
	uint8_t head[12];
	uint8_t format[18];
	bool have_format = false;
	uint32_t bytes = 0;
	uint64_t comment_at = 0;
	uint16_t comment_len = 0;

	if (!source_read(s, 0, head, sizeof(head)) || memcmp(head, "FORM", 4) != 0 || (memcmp(head + 8, "AIFF", 4) != 0 && memcmp(head + 8, "AIFC", 4) != 0))
		return false;
	for (uint64_t at = sizeof(head); next_chunk(s, at, true, &c); at = c.next) {
		if (is(&c, "COMM") && !have_format && c.len >= sizeof(format)) {
			have_format = source_read(s, c.at, format, sizeof(format));
		} else if (is(&c, "SSND")) {
			bytes = c.len;
		} else if (is(&c, "NAME")) {
			give_text(&own, TAG_TITLE, s, c.at, c.len);
		} else if (is(&c, "AUTH")) {
			give_text(&own, TAG_ARTIST, s, c.at, c.len);
		} else if (is(&c, "ANNO")) {
			give_text(&own, TAG_COMMENT, s, c.at, c.len);
		} else if (is(&c, "COMT") && !comment_at && c.len >= 10) {
			uint8_t b[10];

			// How many there are; then the first: its time, a marker, and its length.
			if (source_read(s, c.at, b, sizeof(b)) && get_be16(b)) {
				comment_at = c.at + sizeof(b);
				comment_len = get_be16(b + 8);
			}
		} else if (is(&c, "ID3 ") || is(&c, "id3 ")) {
			read_id3(&id3, s, &c);
		}
	}
	if (comment_at)
		give_text(&own, TAG_COMMENT, s, comment_at, comment_len);
	if (have_format && bytes)
		aiff_sound(tags, format, bytes);
	choose(tags, &id3, &own);
	return true;
}
