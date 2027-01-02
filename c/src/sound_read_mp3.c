#include "sound_read_mp3.h"

#include <string.h>

#include "bytes.h"

// How many frames in a row there have to be behind something that does not belong in such a file
#define ROW 4

static bool same_kind(const struct mp3_head *a, const struct mp3_head *b)
{
	return a->version == b->version && a->layer == b->layer && a->rate == b->rate && a->channels == b->channels;
}

// Whether `count` more frames follow the one at `at`, or the file ends before that.
static bool has_row(const struct mp3_file *f, size_t at, const struct mp3_head *h, unsigned count, bool part)
{
	struct mp3_head next = *h;

	while (count--) {
		at += next.size;
		if (at + 4 > f->len)
			return at <= f->len || part;
		if (!mp3_head_read(&next, f->data + at) || !same_kind(h, &next))
			return false;
	}
	return true;
}

static bool is_empty(const uint8_t *s, size_t len)
{
	for (size_t i = 0; i < len; i++) {
		if (s[i])
			return false;
	}
	return true;
}

// Whether a frame has no sound but says something of the whole file: how many frames with sound it has (if not 0)
static bool is_info(const struct mp3_head *h, const uint8_t *s, uint32_t *count)
{
	const size_t at = 4 + mp3_side_size(h);

	*count = 0;
	if (h->layer != 3)
		return false;
	if (h->size >= at + 8 && (memcmp(s + at, "Xing", 4) == 0 || memcmp(s + at, "Info", 4) == 0) && is_empty(s + 4, at - 4)) {
		if (get_be32(s + at + 4) & 1 && h->size >= at + 12)
			*count = get_be32(s + at + 8);
		return true;
	}
	if (h->size >= 62 && memcmp(s + 36, "VBRI", 4) == 0 && is_empty(s + 4, 32) && get_be16(s + 40) == 1) {
		*count = get_be32(s + 50);
		return true;
	}
	return false;
}

// What comes behind the sound: an APE tag can have a picture in it, and pieces of that look like frames.
static void cut_tags(struct mp3_file *f)
{
	size_t end = f->len;
	const uint8_t *s;
	uint32_t size;

	if (end >= 128 && memcmp(f->data + end - 128, "TAG", 3) == 0)
		end -= 128;
	s = f->data + end - 32;
	if (end < 32 || memcmp(s, "APETAGEX", 8) != 0)
		return;
	size = get_le32(s + 12);
	if (size < 32 || size > end)
		return;
	end -= size;
	// (Its length is without the header.)
	if (end >= 32 && memcmp(f->data + end - 32, "APETAGEX", 8) == 0)
		end -= 32;
	f->len = end;
}

bool mp3_find(struct mp3_file *f, bool part)
{
	uint32_t count;
	size_t at = 0;

	if (!part)
		cut_tags(f);
	while (at < f->len && f->data[at] == 0)
		at++;
	for (size_t start = at; at + 4 <= f->len; at++) {
		if (!mp3_head_read(&f->first, f->data + at) || at + f->first.size > f->len)
			continue;
		if (!has_row(f, at, &f->first, at == start ? 1 : ROW, part))
			continue;
		// (Layers 1 and 2 are not read here.)
		if (f->first.layer != 3)
			return false;
		if (is_info(&f->first, f->data + at, &count))
			at += f->first.size;
		f->at = at;
		f->frames = (uint64_t)count * f->first.frames;
		return true;
	}
	return false;
}

size_t mp3_next(struct mp3_file *f, bool *silent)
{
	struct mp3_head h;
	uint32_t count;

	for (; f->at + 4 <= f->len; f->at++) {
		const uint8_t *const s = f->data + f->at;

		if (!mp3_head_read(&h, s))
			continue;
		if (h.size > f->len - f->at)
			break;
		f->at += h.size;
		if (is_info(&h, s, &count)) {
			f->at--;
			continue;
		}
		*silent = !same_kind(&f->first, &h) || !mp3_decode(f->decoder, &h, s);
		f->damaged += *silent;
		return h.frames;
	}
	return 0;
}
