#include "sound_read_ogg.h"

#include <pthread.h>
#include <stdlib.h>
#include <string.h>

#include "bytes.h"

#define PACKET_MAX (1u << 24)
// A hole longer than this is no hole, but a wrong number.
#define GAP_MAX (1u << 27)
#define NOT_KNOWN UINT64_MAX

//
// Pages
//

static uint32_t sums[256];

static void make_sums(void)
{
	for (uint32_t i = 0; i < 256; i++) {
		uint32_t v = i << 24;

		for (unsigned k = 0; k < 8; k++)
			v = v << 1 ^ (v >> 31 ? 0x04c11db7 : 0);
		sums[i] = v;
	}
}

static uint32_t sum_of(uint32_t sum, const uint8_t *s, size_t len)
{
	for (size_t i = 0; i < len; i++)
		sum = sum << 8 ^ sums[sum >> 24 ^ s[i]];
	return sum;
}

// How long the page at this place is; 0 when there is none, or a damaged one.
static size_t page_at(const struct ogg_file *f, size_t at)
{
	static const uint8_t none[4] = { 0 };
	const uint8_t *const s = f->data + at;
	size_t size;
	uint32_t sum;

	if (f->len - at < 27 || memcmp(s, "OggS\0", 5) != 0 || f->len - at < 27u + s[26])
		return 0;
	size = 27u + s[26];
	for (unsigned i = 0; i < s[26]; i++)
		size += s[27 + i];
	if (size > f->len - at)
		return 0;
	sum = sum_of(0, s, 22);
	sum = sum_of(sum, none, 4);
	return sum_of(sum, s + 26, size - 26) == get_le32(s + 22) ? size : 0;
}

static void skip_rest_of_packet(struct ogg_file *f)
{
	while (f->piece < f->pieces) {
		const unsigned n = f->lens[f->piece++];

		f->place += n;
		if (n < 255)
			return;
	}
}

// The next page with the sound. False at the end.
static bool next_page(struct ogg_file *f)
{
	while (f->at < f->len) {
		const size_t size = page_at(f, f->at);
		const uint8_t *const s = f->data + f->at;
		const uint8_t *found;

		if (!size) {
			found = memchr(s + 1, 'O', f->len - f->at - 1);
			f->at = found ? (size_t)(found - f->data) : f->len;
			continue;
		}
		f->at += size;
		if (get_le32(s + 14) != f->serial)
			continue;
		if (f->begun && get_le32(s + 18) != f->number) {
			f->lost = true;
			f->packet_len = 0;
		}
		f->begun = true;
		f->number = get_le32(s + 18) + 1;
		f->end = (uint64_t)get_le32(s + 10) << 32 | get_le32(s + 6);
		f->lens = s + 27;
		f->pieces = s[26];
		f->piece = 0;
		f->place = (size_t)(s - f->data) + 27 + s[26];
		if (!(s[5] & 1))
			f->packet_len = 0;
		else if (f->packet_len == 0)
			skip_rest_of_packet(f);
		return true;
	}
	return false;
}

// Adds what this page has of the next packet. True when that is complete.
static bool add_pieces(struct ogg_file *f)
{
	while (f->piece < f->pieces) {
		const unsigned n = f->lens[f->piece++];

		if (f->packet_len + n > f->room && f->room < PACKET_MAX) {
			const size_t room = 2 * f->room + 65536;
			uint8_t *const more = realloc(f->packet, room);

			if (!more)
				return false;
			f->packet = more;
			f->room = room;
		}
		if (f->packet_len + n <= f->room) {
			memcpy(f->packet + f->packet_len, f->data + f->place, n);
			f->packet_len += n;
		}
		f->place += n;
		if (n < 255)
			return true;
	}
	return false;
}

static bool next_packet(struct ogg_file *f)
{
	f->packet_len = 0;
	while (!add_pieces(f)) {
		if (!next_page(f))
			return false;
	}
	return true;
}

//
// Sound
//

// How many frames come from the packet that is there and from the ones behind it on this page (`f` is a copy).
static int64_t frames_of_page(struct ogg_file f, int before)
{
	int64_t frames = vorbis_length(f.decoder, f.packet, f.packet_len, &before);

	while (f.piece < f.pieces) {
		const size_t at = f.place;

		skip_rest_of_packet(&f);
		// (The last one can go on on the next page.)
		if (f.lens[f.piece - 1] < 255)
			frames += vorbis_length(f.decoder, f.data + at, f.place - at, &before);
	}
	return frames;
}

static bool find_sound(struct ogg_file *f)
{
	size_t size;

	while (f->at < f->len && (size = page_at(f, f->at)) && f->data[f->at + 5] & 2) {
		const uint8_t *const s = f->data + f->at;

		if (size >= 27u + s[26] + 7 && memcmp(s + 27 + s[26], "\x01vorbis", 7) == 0) {
			f->serial = get_le32(s + 14);
			return true;
		}
		f->at += size;
	}
	return false;
}

// What the last page says
static void find_length(struct ogg_file *f)
{
	for (size_t at = f->len; at-- > 0 && f->len - at < 1u << 18;) {
		if (f->data[at] == 'O' && page_at(f, at) && get_le32(f->data + at + 14) == f->serial) {
			const int64_t end = (int64_t)((uint64_t)get_le32(f->data + at + 10) << 32 | get_le32(f->data + at + 6));

			if (end >= 0 && end > f->first)
				f->frames = (uint64_t)(end - f->first);
			return;
		}
	}
}

bool ogg_open(struct ogg_file *f)
{
	static pthread_once_t once = PTHREAD_ONCE_INIT;

	pthread_once(&once, make_sums);
	f->decoder = calloc(1, sizeof(*f->decoder));
	if (!f->decoder || !find_sound(f) || !next_packet(f) || !vorbis_begin(f->decoder, f->packet, f->packet_len))
		return false;
	// (The second packet has the tags.)
	if (!next_packet(f) || !next_packet(f) || !vorbis_setup(f->decoder, f->packet, f->packet_len))
		return false;
	f->ready = next_packet(f);
	if (f->ready && f->end != NOT_KNOWN) {
		f->first = (int64_t)f->end - frames_of_page(*f, -1);
		find_length(f);
	}
	return true;
}

// Pages are missing: how many frames that are
static uint64_t hole(struct ogg_file *f)
{
	const int64_t end = (int64_t)(f->end - (uint64_t)f->first - f->done);
	int64_t gap;

	f->lost = false;
	// (Only the numbers of the pages are wrong)
	if (f->end != NOT_KNOWN && end == frames_of_page(*f, f->decoder->before))
		return 0;
	f->decoder->before = -1;
	f->damaged++;
	gap = f->end == NOT_KNOWN ? 0 : end - frames_of_page(*f, -1);
	return gap > 0 && gap < GAP_MAX ? (uint64_t)gap : 0;
}

size_t ogg_next(struct ogg_file *f, uint64_t *gap)
{
	*gap = 0;
	while (f->ready || next_packet(f)) {
		int before;
		size_t n;

		f->ready = false;
		// (Only packets with an even number have sound.)
		if (f->packet_len == 0 || f->packet[0] & 1)
			continue;
		if (f->lost)
			*gap = hole(f);
		before = f->decoder->before;
		n = vorbis_length(f->decoder, f->packet, f->packet_len, &before);
		if (!vorbis_decode(f->decoder, f->packet, f->packet_len)) {
			memset(f->decoder->out, 0, sizeof(f->decoder->out));
			f->damaged++;
		}
		f->done += *gap + n;
		if (*gap || n)
			return n;
	}
	return 0;
}

void ogg_close(struct ogg_file *f)
{
	if (f->decoder)
		vorbis_free(f->decoder);
	free(f->decoder);
	free(f->packet);
}
