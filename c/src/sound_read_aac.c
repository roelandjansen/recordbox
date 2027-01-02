#include "sound_read_aac.h"

#include <stdlib.h>
#include <string.h>

#include "sound_read_bits.h"

static const uint32_t RATES[13] = { 96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350 };

//
// MP4
//

static uint32_t take_rate(struct bits *b)
{
	const unsigned n = take_bits(b, 4);

	return n == 15 ? take_bits(b, 24) : n < 13 ? RATES[n] : 0;
}

// What the decoder has to know. False for what it cannot read.
static bool read_setup(struct aac_file *f, struct mp4_part s)
{
	struct bits b = { .data = s.at, .end = s.len };
	unsigned kind;

	if (s.len < 2)
		return false;
	kind = take_bits(&b, 5);
	f->rate = take_rate(&b);
	f->channels = take_bits(&b, 4);
	// (These have something extra for the highest sounds. Without that they play too, with half of the rate.)
	if (kind == 5 || kind == 29) {
		take_rate(&b);
		kind = take_bits(&b, 5);
	}
	// (The next bit stands for blocks of 960 frames.)
	return kind == 2 && !take_bits(&b, 1) && f->rate && (f->channels == 1 || f->channels == 2) && place_of_bits(&b) <= s.len;
}

// The part with this number in a list of them, each with its length in up to four bytes
static struct mp4_part item(struct mp4_part in, unsigned number)
{
	while (in.len >= 2) {
		const unsigned here = in.at[0];
		size_t len = 0;
		size_t head = 1;
		bool more = true;

		while (more && head < 5 && head < in.len) {
			len = len << 7 | (in.at[head] & 127);
			more = in.at[head++] & 128;
		}
		if (len > in.len - head)
			len = in.len - head;
		if (here == number)
			return (struct mp4_part){ in.at + head, len };
		in.at += head + len;
		in.len -= head + len;
	}
	return (struct mp4_part){ 0 };
}

static struct mp4_part cut_start(struct mp4_part p, size_t n)
{
	return n <= p.len ? (struct mp4_part){ p.at + n, p.len - n } : (struct mp4_part){ 0 };
}

bool aac_look_mp4(struct aac_file *f, const struct mp4 *m)
{
	struct mp4_part s;

	if (!mp4_is(m, "mp4a"))
		return false;
	s = item(cut_start(mp4_setting(m, "esds"), 4), 3);
	if (s.len < 3)
		return false;
	{
		const unsigned flags = s.at[2];
		size_t skip = 3 + (flags & 0x80 ? 2 : 0);

		if (flags & 0x40)
			skip += skip < s.len ? 1u + s.at[skip] : 1;
		skip += flags & 0x20 ? 2 : 0;
		s = item(cut_start(s, skip), 4);
	}
	// (MP3 can be in such a file too.)
	if (s.len < 13 || (s.at[0] != 0x40 && s.at[0] != 0x66 && s.at[0] != 0x67))
		return false;
	return read_setup(f, item(cut_start(s, 13), 5));
}

//
// AAC on its own: each block has 7 or 9 bytes before it
//

struct head {
	uint32_t rate;
	unsigned channels;
	size_t start;				// of the sound, from the start of the head
	size_t size;				// of all
};

static bool read_head(struct head *h, const uint8_t *s, size_t len)
{
	if (len < 7 || s[0] != 0xff || (s[1] & 0xf6) != 0xf0 || (s[2] >> 2 & 15) > 12)
		return false;
	h->rate = RATES[s[2] >> 2 & 15];
	h->channels = (s[2] & 1u) << 2 | s[3] >> 6;
	h->start = s[1] & 1 ? 7 : 9;
	h->size = (size_t)(s[3] & 3) << 11 | (size_t)s[4] << 3 | s[5] >> 5;
	// (Only the kind of AAC that can be read, and one block at a time)
	return s[2] >> 6 == 1 && h->size > h->start && (s[6] & 3) == 0;
}

static bool same(const struct head *h, const struct aac_file *f)
{
	return h->rate == f->rate && h->channels == f->channels;
}

bool aac_look(struct aac_file *f, bool part)
{
	struct head h;
	size_t at = 0;
	unsigned seen = 0;

	if (!read_head(&h, f->data, f->len) || h.channels < 1 || h.channels > 2)
		return false;
	f->rate = h.rate;
	f->channels = h.channels;
	// A few in a row: that is no accident.
	while (seen < 5 && at < f->len && read_head(&h, f->data + at, f->len - at) && same(&h, f)) {
		at += h.size;
		seen++;
	}
	return seen == 5 || (!part && seen && at >= f->len);
}

static bool next_block(struct aac_file *f, const uint8_t **data, size_t *len)
{
	bool lost = false;
	struct head h;

	while (f->at + 7 <= f->len) {
		const uint8_t *const s = f->data + f->at;

		if (read_head(&h, s, f->len - f->at) && same(&h, f)) {
			// (The last one may be cut off.)
			if (h.size > f->len - f->at)
				break;
			f->at += h.size;
			f->damaged += lost;
			*data = s + h.start;
			*len = h.size - h.start;
			return true;
		}
		lost = true;
		f->at++;
	}
	return false;
}

//
// Sound
//

bool aac_open(struct aac_file *f)
{
	f->decoder = malloc(sizeof(*f->decoder));
	if (f->decoder)
		aac_begin(f->decoder, f->rate, f->channels);
	return f->decoder;
}

bool aac_next(struct aac_file *f, struct mp4 *m, int fd)
{
	const uint8_t *data;
	size_t len;

	if (f->data ? !next_block(f, &data, &len) : !mp4_next(m, fd, &data, &len))
		return false;
	if (!data || !aac_decode(f->decoder, data, len)) {
		memset(f->decoder->out, 0, sizeof(f->decoder->out));
		f->damaged++;
	}
	return true;
}
