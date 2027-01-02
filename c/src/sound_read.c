#define _GNU_SOURCE

#include "sound_read.h"

#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "bytes.h"
#include "sound_read_aac.h"
#include "sound_read_alac.h"
#include "sound_read_file.h"
#include "sound_read_flac.h"
#include "sound_read_mp3.h"
#include "sound_read_mp4.h"
#include "sound_read_ogg.h"

#define CHANNELS_MAX 26
#define PART 65536

enum number {
	NUMBER_SIGNED,
	NUMBER_UNSIGNED,
	NUMBER_FLOAT,
};

// How the samples are in the file
struct form {
	enum number number;
	bool big;				// the highest byte first
	unsigned width;				// bytes of one sample; of these only the highest ones may be used
	uint32_t places;			// where the channels belong, a bit for each
	uint64_t at;
	uint64_t len;
};

struct sound_reader {
	int fd;
	struct sound_info info;
	struct form form;
	float shares[CHANNELS_MAX][2];		// of each channel in left and right
	uint8_t part[PART];
	uint8_t *file;				// FLAC, MP3, Vorbis and AAC on its own
	struct flac flac;
	struct alac alac;
	struct mp4 mp4;				// where Apple Lossless and AAC are
	struct aac_file aac;
	struct ogg_file ogg;
	struct mp3_file mp3;
	uint64_t gap;				// silent frames that come first
	size_t block;				// frames that came out of the last block
	size_t used;
	unsigned bits;
	bool silent;				// the last block
};

static const char NONSENSE[] = "the file is damaged";
static const char UNREADABLE[] = "the file cannot be read";
static const char NO_SOUND[] = "there is no sound in the file";


size_t sound_read_at(int fd, uint64_t at, void *out, size_t len)
{
	size_t done = 0;

	while (done < len) {
		const ssize_t n = pread(fd, (uint8_t *)out + done, len - done, (off_t)(at + done));

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			break;
		done += (size_t)n;
	}
	return done;
}

//
// WAV and AIFF
//

static uint32_t first_places(unsigned channels)
{
	return (uint32_t)((1ull << channels) - 1);
}

// As many places as there are channels: others are added at the top, or taken away there.
static uint32_t fit_places(uint32_t places, unsigned channels)
{
	while ((unsigned)__builtin_popcount(places) > channels)
		places &= ~(1u << (31 - __builtin_clz(places)));
	while ((unsigned)__builtin_popcount(places) < channels)
		places |= 1u << (places ? 32 - __builtin_clz(places) : 0);
	return places;
}

static bool is_wide(unsigned width, enum number number)
{
	return number == NUMBER_FLOAT ? width == 4 || width == 8 : width >= 1 && width <= 4;
}

// SOUND_OTHER for samples that cannot be read here
static const char *read_wav_form(const uint8_t *s, size_t len, struct sound_info *info, struct form *form)
{
	static const uint8_t usual[14] = { 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71 };
	static const uint8_t around[14] = { 0x00, 0x00, 0x00, 0x00, 0x21, 0x07, 0xd3, 0x11, 0x86, 0x44, 0xc8, 0xc1, 0xca, 0x00 };
	unsigned tag;
	unsigned frame;

	if (len < 16)
		return NONSENSE;
	tag = get_le16(s);
	info->channels = get_le16(s + 2);
	info->rate = get_le32(s + 4);
	frame = get_le16(s + 12);
	info->bits = get_le16(s + 14);
	if (info->channels == 0 || info->channels > CHANNELS_MAX)
		return NONSENSE;
	form->places = first_places(info->channels);
	if (tag == 0xfffe) {
		if (len < 40)
			return NONSENSE;
		tag = memcmp(s + 26, usual, 14) == 0 || memcmp(s + 26, around, 14) == 0 ? get_le16(s + 24) : 0;
		form->places = fit_places(get_le32(s + 20), info->channels);
	}
	if (tag != 1 && tag != 3) {
		info->kind = SOUND_OTHER;
		return NULL;
	}
	form->width = frame % info->channels == 0 ? frame / info->channels : 0;
	if (form->width * 8 < info->bits)
		form->width = (info->bits + 7u) / 8;
	form->number = tag == 3 ? NUMBER_FLOAT : form->width == 1 ? NUMBER_UNSIGNED : NUMBER_SIGNED;
	form->big = false;
	return info->bits && is_wide(form->width, form->number) ? NULL : NONSENSE;
}

// A rate is a number of 80 bits.
static uint32_t read_rate(const uint8_t *s)
{
	const int exponent = (s[0] & 0x7f) << 8 | s[1];
	const double v = ldexp((double)get_be32(s + 2), exponent - 16383 - 31) + ldexp((double)get_be32(s + 6), exponent - 16383 - 63);

	return s[0] & 0x80 || !(v < 4e9) ? 0 : (uint32_t)v;
}

static const char *read_aiff_form(const uint8_t *s, size_t len, bool packed, struct sound_info *info, struct form *form)
{
	if (len < (packed ? 22 : 18))
		return NONSENSE;
	info->channels = get_be16(s);
	info->frames = get_be32(s + 2);
	info->bits = get_be16(s + 6);
	info->rate = read_rate(s + 8);
	if (info->channels == 0 || info->channels > CHANNELS_MAX)
		return NONSENSE;
	form->places = first_places(info->channels);
	form->number = NUMBER_SIGNED;
	form->big = true;
	form->width = (info->bits + 7u) / 8;
	if (packed) {
		const char *const way = (const char *)s + 18;

		if (strncasecmp(way, "sowt", 4) == 0) {
			form->big = false;
		} else if (strncasecmp(way, "fl32", 4) == 0 || strncasecmp(way, "fl64", 4) == 0) {
			form->number = NUMBER_FLOAT;
			info->bits = way[2] == '3' ? 32 : 64;
			form->width = info->bits / 8;
		} else if (strncasecmp(way, "none", 4) != 0 && strncasecmp(way, "twos", 4) != 0 && strncasecmp(way, "in24", 4) != 0 && strncasecmp(way, "in32", 4) != 0) {
			info->kind = SOUND_OTHER;
			return NULL;
		}
	}
	return info->bits && is_wide(form->width, form->number) ? NULL : NONSENSE;
}

// Goes through the parts of the file. What they say of their length may be wrong; only what is there counts.
static const char *read_parts(int fd, uint64_t size, struct sound_info *info, struct form *form)
{
	const bool wav = info->kind == SOUND_WAV;
	bool have_form = false;
	bool have_sound = false;
	uint64_t declared = 0;
	uint8_t s[40];
	bool packed;

	sound_read_at(fd, 0, s, 12);
	packed = memcmp(s + 8, "AIFC", 4) == 0;
	for (uint64_t at = 12; !(have_form && have_sound) && sound_read_at(fd, at, s, 8) == 8;) {
		uint64_t len = wav ? get_le32(s + 4) : get_be32(s + 4);
		const bool is_form = memcmp(s, wav ? "fmt " : "COMM", 4) == 0;
		const bool is_sound = memcmp(s, wav ? "data" : "SSND", 4) == 0;

		at += 8;
		if (is_form && !have_form) {
			const size_t n = sound_read_at(fd, at, s, len < sizeof(s) ? (size_t)len : sizeof(s));
			const char *const why = wav ? read_wav_form(s, n, info, form) : read_aiff_form(s, n, packed, info, form);

			if (why || info->kind == SOUND_OTHER)
				return why;
			have_form = true;
		} else if (is_sound && !have_sound) {
			have_sound = true;
			form->at = at;
			declared = len;
			if (!wav) {
				if (len < 8 || sound_read_at(fd, at, s, 8) != 8)
					return NONSENSE;
				form->at += 8 + (uint64_t)get_be32(s);
				declared = len - 8 < get_be32(s) ? 0 : len - 8 - get_be32(s);
			}
		}
		at += len + (len & 1);
	}
	if (!have_form || !have_sound)
		return NO_SOUND;
	form->len = form->at < size ? size - form->at : 0;
	if (wav) {
		// (A program that did not know the length while it wrote)
		info->frames = declared == UINT32_MAX ? 0 : declared / (form->width * info->channels);
	} else if (info->frames == 0) {
		info->frames = declared / (form->width * info->channels);
	}
	if (declared != (wav ? UINT32_MAX : UINT32_MAX - 8) && declared < form->len)
		form->len = declared;
	if (info->frames && info->frames * (form->width * info->channels) < form->len)
		form->len = info->frames * (form->width * info->channels);
	return info->rate ? NULL : NONSENSE;
}

// One sample; what is not used of its bytes is 0.
static float sample_at(const struct form *form, const uint8_t *s)
{
	uint64_t v = 0;
	float f;
	double d;

	for (unsigned i = 0; i < form->width; i++)
		v = v << 8 | s[form->big ? i : form->width - 1 - i];
	if (form->number == NUMBER_UNSIGNED)
		return (float)((int)v - 128) / 128.0f;
	if (form->number == NUMBER_SIGNED)
		return (float)((double)(int32_t)((uint32_t)v << (32 - 8 * form->width)) / 2147483648.0);
	if (form->width == 8) {
		memcpy(&d, &v, 8);
		f = (float)d;
	} else {
		const uint32_t w = (uint32_t)v;

		memcpy(&f, &w, 4);
	}
	return isfinite(f) ? f : 0;
}

//
// FLAC
//

// Where it begins: behind the tags that some programs put before it
static uint64_t flac_start(int fd)
{
	uint8_t s[10];
	uint64_t at = 0;

	while (sound_read_at(fd, at, s, 10) == 10 && memcmp(s, "ID3", 3) == 0)
		at += 10 + ((uint64_t)(s[6] & 127) << 21 | (uint64_t)(s[7] & 127) << 14 | (uint64_t)(s[8] & 127) << 7 | (s[9] & 127)) + (s[5] & 0x10 ? 10 : 0);
	return at;
}

static const char *read_flac_form(int fd, uint64_t at, struct sound_info *info, struct flac *flac)
{
	uint8_t s[26];

	// (The first part always has the same length.)
	if (sound_read_at(fd, at, s, sizeof(s)) != sizeof(s) || (s[4] & 0x7f) != 0 || (get_be32(s + 4) & 0xffffff) != 34)
		return NONSENSE;
	info->rate = get_be32(s + 18) >> 12;
	info->channels = (uint16_t)((s[20] >> 1 & 7) + 1);
	info->bits = (uint16_t)(((s[20] & 1) << 4 | s[21] >> 4) + 1);
	info->frames = (uint64_t)(s[21] & 15) << 32 | get_be32(s + 22);
	flac->block = get_be16(s + 10);
	flac->channels = info->channels;
	flac->bits = info->bits;
	flac->total = info->frames;
	if (info->bits < 4 || info->bits > 24 || flac->block < 16)
		info->kind = SOUND_OTHER;
	return info->rate || info->kind == SOUND_OTHER ? NULL : NONSENSE;
}

static const char *load_flac(struct sound_reader *r, uint64_t start, uint64_t size)
{
	uint64_t at = start + 4;
	uint8_t s[4];
	bool last = false;

	while (!last) {
		if (sound_read_at(r->fd, at, s, 4) != 4)
			return NO_SOUND;
		last = s[0] & 0x80;
		at += 4 + (get_be32(s) & 0xffffff);
	}
	if (at >= size)
		return NO_SOUND;
	r->file = malloc((size_t)(size - at));
	r->flac.samples = malloc(sizeof(int32_t) * FLAC_BLOCK_MAX * r->info.channels);
	if (!r->file || !r->flac.samples)
		return "out of memory";
	r->flac.data = r->file;
	r->flac.len = sound_read_at(r->fd, at, r->file, (size_t)(size - at));
	return NULL;
}

//
// Vorbis
//

static const char *look_ogg(struct sound_reader *r, uint64_t size)
{
	r->file = malloc((size_t)size);
	if (!r->file)
		return "out of memory";
	r->ogg.data = r->file;
	r->ogg.len = sound_read_at(r->fd, 0, r->file, (size_t)size);
	if (ogg_open(&r->ogg))
		r->info = (struct sound_info){ SOUND_VORBIS, r->ogg.decoder->rate, (uint16_t)r->ogg.decoder->channels, 0, r->ogg.frames };
	return NULL;
}

//
// MP3, and AAC on its own
//

// How much of a file is looked at to see if it is one
#define LOOK (1u << 20)

static void look_packed(int fd, uint64_t at, struct sound_info *info)
{
	uint8_t *const data = malloc(LOOK);
	struct mp3_file mp3 = { .data = data };
	struct aac_file aac = { .data = data };
	const uint8_t *s = data;

	if (!data)
		return;
	mp3.len = aac.len = sound_read_at(fd, at, data, LOOK);
	if (aac_look(&aac, aac.len == LOOK))
		*info = (struct sound_info){ SOUND_AAC, aac.rate, (uint16_t)aac.channels, 0, 0 };
	// (Other kinds of files have things in them that look like MP3.)
	else if (mp3.len >= 4 && memcmp(s, "\x1a\x45\xdf\xa3", 4) != 0 && memcmp(s, "caff", 4) != 0 && !(s[0] == 0xff && (s[1] & 0xf6) == 0xf0) && mp3_find(&mp3, mp3.len == LOOK))
		*info = (struct sound_info){ SOUND_MP3, mp3.first.rate, (uint16_t)mp3.first.channels, 0, mp3.frames };
	free(data);
}

static const char *load_packed(struct sound_reader *r, uint64_t start, uint64_t size)
{
	r->file = malloc((size_t)(size - start));
	if (!r->file)
		return "out of memory";
	size = sound_read_at(r->fd, start, r->file, (size_t)(size - start));
	if (r->info.kind == SOUND_AAC) {
		r->aac.data = r->file;
		r->aac.len = (size_t)size;
		return aac_look(&r->aac, false) ? NULL : NO_SOUND;
	}
	r->mp3.decoder = calloc(1, sizeof(*r->mp3.decoder));
	if (!r->mp3.decoder)
		return "out of memory";
	r->mp3.data = r->file;
	r->mp3.len = (size_t)size;
	return mp3_find(&r->mp3, false) ? NULL : NO_SOUND;
}

//
// Files
//

static const char *look(struct sound_reader *r, uint64_t *start, uint64_t *size)
{
	struct sound_info *const info = &r->info;
	const int fd = r->fd;
	struct stat st;
	uint8_t s[12] = { 0 };

	*info = (struct sound_info){ 0 };
	*start = 0;
	if (fstat(fd, &st) != 0 || !S_ISREG(st.st_mode))
		return UNREADABLE;
	*size = (uint64_t)st.st_size;
	sound_read_at(fd, 0, s, 12);
	if (memcmp(s, "RIFF", 4) == 0 && memcmp(s + 8, "WAVE", 4) == 0)
		info->kind = SOUND_WAV;
	else if (memcmp(s, "FORM", 4) == 0 && (memcmp(s + 8, "AIFF", 4) == 0 || memcmp(s + 8, "AIFC", 4) == 0))
		info->kind = SOUND_AIFF;
	if (info->kind)
		return read_parts(fd, *size, info, &r->form);
	if (memcmp(s + 4, "ftyp", 4) == 0) {
		bool damaged;

		if (!mp4_find(&r->mp4, fd, *size))
			return NULL;
		if (aac_look_mp4(&r->aac, &r->mp4)) {
			*info = (struct sound_info){ SOUND_AAC, r->aac.rate, (uint16_t)r->aac.channels, 0, mp4_frames(&r->mp4, r->aac.rate) };
			return NULL;
		}
		if (!alac_look(&r->alac, &r->mp4, &damaged))
			return NULL;
		*info = (struct sound_info){ SOUND_ALAC, r->alac.rate, r->alac.channels, r->alac.bits, r->alac.frames };
		return damaged ? NONSENSE : NULL;
	}
	if (memcmp(s, "OggS", 4) == 0)
		return look_ogg(r, *size);
	*start = flac_start(fd);
	if (sound_read_at(fd, *start, s, 4) != 4 || memcmp(s, "fLaC", 4) != 0) {
		look_packed(fd, *start, info);
		return NULL;
	}
	info->kind = SOUND_FLAC;
	return read_flac_form(fd, *start, info, &r->flac);
}

const char *sound_probe(const char *path, struct sound_info *info)
{
	struct sound_reader *const r = calloc(1, sizeof(*r));
	const char *why;
	uint64_t start;
	uint64_t size;

	*info = (struct sound_info){ 0 };
	if (!r)
		return "out of memory";
	r->fd = open(path, O_RDONLY | O_CLOEXEC);
	why = r->fd < 0 ? UNREADABLE : look(r, &start, &size);
	*info = r->info;
	sound_close(r);
	return why;
}

// How much of each channel goes to the left and to the right: those in the middle and at the back less loud, and nothing
// of those for the lowest sounds.
static void share_out(struct sound_reader *r)
{
	static const uint32_t left = 0x10 | 0x200 | 0x40 | 0x40000;
	static const uint32_t right = 0x20 | 0x400 | 0x80 | 0x80000;
	static const uint32_t low = 0x8 | 0x2000000;
	static const uint32_t flac[FLAC_CHANNELS] = { 0x1, 0x3, 0x7, 0x33, 0x37, 0x3f, 0x70f, 0x63f };
	const float g = 0.707106781186547524400844362104849039f;
	uint32_t places = r->form.places ? r->form.places : flac[r->info.channels - 1];

	for (unsigned c = 0; c < r->info.channels; c++) {
		const uint32_t place = places & (0 - places);
		float *const share = r->shares[c];

		places &= places - 1;
		if (place == 1 || place == 2) {
			share[0] = place == 1;
			share[1] = place == 2;
		} else if (place == 4) {
			share[0] = share[1] = g;
		} else if (place & low) {
			share[0] = share[1] = 0;
		} else if (place & (left | right)) {
			share[0] = place & left ? g : 0;
			share[1] = place & right ? g : 0;
		} else {
			share[0] = share[1] = 0.5f * g;
		}
	}
}

const char *sound_open(const char *path, struct sound_info *info, struct sound_reader **reader)
{
	struct sound_reader *const r = calloc(1, sizeof(*r));
	const char *why;
	uint64_t start;
	uint64_t size;

	*reader = NULL;
	*info = (struct sound_info){ 0 };
	if (!r)
		return "out of memory";
	r->fd = open(path, O_RDONLY | O_CLOEXEC);
	why = r->fd < 0 ? UNREADABLE : look(r, &start, &size);
	if (!why && r->info.kind == SOUND_FLAC)
		why = load_flac(r, start, size);
	if (!why && (r->info.kind == SOUND_MP3 || (r->info.kind == SOUND_AAC && !r->mp4.moov)))
		why = load_packed(r, start, size);
	if (!why && r->info.kind == SOUND_ALAC && !alac_begin(&r->alac))
		why = "out of memory";
	if (!why && r->info.kind == SOUND_AAC && !aac_open(&r->aac))
		why = "out of memory";
	*info = r->info;
	if (why || r->info.kind == SOUND_OTHER) {
		sound_close(r);
		return why;
	}
	share_out(r);
	*reader = r;
	return NULL;
}

static void mix(const struct sound_reader *r, const float *in, float *out)
{
	out[0] = out[1] = 0;
	for (unsigned c = 0; c < r->info.channels; c++) {
		out[0] += in[c] * r->shares[c][0];
		out[1] += in[c] * r->shares[c][1];
	}
}

static size_t take_plain(struct sound_reader *r, float *out, size_t room)
{
	const unsigned channels = r->info.channels;
	const size_t width = (size_t)r->form.width * channels;
	size_t n = PART / width < room ? PART / width : room;

	if (r->form.len / width < n)
		n = (size_t)(r->form.len / width);
	n = sound_read_at(r->fd, r->form.at, r->part, n * width) / width;
	r->form.at += n * width;
	r->form.len = n ? r->form.len - n * width : 0;
	for (size_t i = 0; i < n; i++) {
		const uint8_t *s = r->part + i * width;
		float one[CHANNELS_MAX];

		for (unsigned c = 0; c < channels; c++, s += r->form.width)
			one[c] = sample_at(&r->form, s);
		if (channels > 2) {
			mix(r, one, out + 2 * i);
		} else {
			out[2 * i] = one[0];
			out[2 * i + 1] = one[channels - 1];
		}
	}
	return n;
}

static size_t take_gap(struct sound_reader *r, float *out, size_t room)
{
	const size_t n = r->gap < room ? (size_t)r->gap : room;

	memset(out, 0, n * 2 * sizeof(*out));
	r->gap -= n;
	return n;
}

static size_t take_blocks(struct sound_reader *r, float *out, size_t room)
{
	const unsigned channels = r->info.channels;
	const int32_t *samples;
	float scale;
	size_t n;
	const uint8_t *data;
	size_t len;

	if (r->gap == 0 && r->used == r->block) {
		r->used = 0;
		if (r->info.kind == SOUND_ALAC) {
			r->block = mp4_next(&r->mp4, r->fd, &data, &len) ? alac_read(&r->alac, data, len) : 0;
			r->bits = r->info.bits;
		} else {
			r->block = flac_next(&r->flac, &r->gap, &r->bits);
		}
	}
	if (r->gap)
		return take_gap(r, out, room);
	n = r->block - r->used < room ? r->block - r->used : room;
	if (n == 0)
		return 0;
	scale = 1.0f / (float)(1u << (r->bits - 1));
	samples = r->info.kind == SOUND_ALAC ? r->alac.samples : r->flac.samples;
	for (size_t i = 0; i < n; i++) {
		const int32_t *const s = samples + r->used + i;
		float one[FLAC_CHANNELS];

		if (channels <= 2) {
			out[2 * i] = (float)s[0] * scale;
			out[2 * i + 1] = (float)s[(size_t)(channels - 1) * FLAC_BLOCK_MAX] * scale;
			continue;
		}
		for (unsigned c = 0; c < channels; c++)
			one[c] = (float)s[(size_t)c * FLAC_BLOCK_MAX] * scale;
		mix(r, one, out + 2 * i);
	}
	r->used += n;
	return n;
}

static size_t take_packed(struct sound_reader *r, float *out, size_t room)
{
	const bool aac = r->info.kind == SOUND_AAC;
	const unsigned second = r->info.channels - 1u;
	size_t n;

	if (r->used == r->block) {
		r->used = 0;
		if (aac)
			r->block = aac_next(&r->aac, &r->mp4, r->fd) ? AAC_BLOCK : 0;
		else
			r->block = mp3_next(&r->mp3, &r->silent);
	}
	n = r->block - r->used < room ? r->block - r->used : room;
	for (size_t i = 0; i < n; i++) {
		for (unsigned c = 0; c < 2; c++) {
			const float *const s = aac ? r->aac.decoder->out[c * second] : r->mp3.decoder->out[c * second];

			out[2 * i + c] = r->silent ? 0 : s[r->used + i];
		}
	}
	r->used += n;
	return n;
}

static size_t take_ogg(struct sound_reader *r, float *out, size_t room)
{
	// The channels in the order that they have elsewhere
	static const uint8_t order[VORBIS_CHANNELS][VORBIS_CHANNELS] = {
		{ 0 }, { 0, 1 }, { 0, 2, 1 }, { 0, 1, 2, 3 }, { 0, 2, 1, 3, 4 }, { 0, 2, 1, 4, 5, 3 }, { 0, 2, 1, 5, 6, 4, 3 }, { 0, 2, 1, 6, 7, 4, 5, 3 },
	};
	const unsigned channels = r->info.channels;
	size_t n;

	if (r->gap == 0 && r->used == r->block) {
		r->used = 0;
		r->block = ogg_next(&r->ogg, &r->gap);
	}
	if (r->gap)
		return take_gap(r, out, room);
	n = r->block - r->used < room ? r->block - r->used : room;
	for (size_t i = 0; i < n; i++) {
		float one[VORBIS_CHANNELS];

		for (unsigned c = 0; c < channels; c++)
			one[order[channels - 1][c]] = r->ogg.decoder->out[c][r->used + i];
		if (channels > 2) {
			mix(r, one, out + 2 * i);
		} else {
			out[2 * i] = one[0];
			out[2 * i + 1] = one[channels - 1];
		}
	}
	r->used += n;
	return n;
}

size_t sound_take(struct sound_reader *r, float *out, size_t room)
{
	if (room == 0)
		return 0;
	if (r->info.kind == SOUND_VORBIS)
		return take_ogg(r, out, room);
	if (r->info.kind == SOUND_MP3 || r->info.kind == SOUND_AAC)
		return take_packed(r, out, room);
	return r->info.kind == SOUND_FLAC || r->info.kind == SOUND_ALAC ? take_blocks(r, out, room) : take_plain(r, out, room);
}

size_t sound_damaged(const struct sound_reader *r)
{
	return r->flac.damaged + r->alac.damaged + r->mp3.damaged + r->aac.damaged + r->ogg.damaged;
}

void sound_close(struct sound_reader *r)
{
	if (!r)
		return;
	if (r->fd >= 0)
		close(r->fd);
	free(r->file);
	free(r->mp3.decoder);
	free(r->aac.decoder);
	ogg_close(&r->ogg);
	free(r->flac.samples);
	alac_free(&r->alac);
	mp4_free(&r->mp4);
	free(r);
}
