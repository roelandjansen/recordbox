// Reading the sound in files: what the library wrote itself, and files with errors in them

#define _DEFAULT_SOURCE

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "aac_files.h"
#include "alac_files.h"
#include "mp3_files.h"
#include "vorbis_files.h"
#include "../src/bytes.h"
#include "../src/sound_file.h"
#include "../src/sound_read.h"

#define FRAMES 30000

static int failures;
static char path[] = "/tmp/test_sound_read_XXXXXX";

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

struct got {
	const char *why;
	struct sound_info info;
	float *s;
	size_t count;
	size_t damaged;
};

static struct got read_data(const void *data, size_t len, size_t room)
{
	struct got g = { .s = malloc(sizeof(float) * 2 * 400000) };
	struct sound_reader *r;
	FILE *f;
	size_t n;

	// (Writing over the old one is slow.)
	remove(path);
	f = fopen(path, "wb");
	fwrite(data, 1, len, f);
	fclose(f);
	g.why = sound_open(path, &g.info, &r);
	if (r) {
		while (g.count + room <= 400000 && (n = sound_take(r, g.s + 2 * g.count, room)) > 0)
			g.count += n;
		g.damaged = sound_damaged(r);
	}
	sound_close(r);
	return g;
}

// Waves with some noise, in `bits`
static int32_t *make(size_t frames, unsigned channels, unsigned bits)
{
	int32_t *const s = malloc(sizeof(*s) * frames * channels);
	uint32_t seed = 1;

	for (size_t i = 0; i < frames * channels; i++) {
		seed = seed * 1103515245 + 12345;
		s[i] = (int32_t)((sin((double)(i / channels) * 0.03 * (double)(i % channels + 1)) * 0.7 + (double)(seed >> 16 & 255) * 0.001) * (double)((1 << (bits - 1)) - 1));
	}
	return s;
}

static bool same(const struct got *g, size_t at, const int32_t *s, size_t from, size_t frames, unsigned channels, unsigned bits)
{
	for (size_t i = 0; i < frames; i++) {
		const float l = (float)s[(from + i) * channels] / (float)(1 << (bits - 1));
		const float r = (float)s[(from + i) * channels + channels - 1] / (float)(1 << (bits - 1));

		if (g->s[2 * (at + i)] != l || g->s[2 * (at + i) + 1] != r) {
			printf("frame %zu\n", at + i);
			return false;
		}
	}
	return true;
}

static void check_own(void)
{
	for (uint16_t channels = 1; channels <= 2; channels++) {
		for (uint16_t bits = 16; bits <= 24; bits += 8) {
			int32_t *const s = make(FRAMES, channels, bits);
			const struct sound sound = { .samples = s, .count = (size_t)FRAMES * channels, .channels = channels, .bits = bits, .rate = 48000 };

			for (int kind = SOUND_WAV; kind <= SOUND_FLAC; kind++) {
				struct buf b = { 0 };
				struct got g;

				if (kind == SOUND_WAV)
					sound_wav(&b, &sound);
				else if (kind == SOUND_AIFF)
					sound_aiff(&b, &sound);
				else
					sound_flac(&b, &sound, channels == 1 ? 0 : 8);
				g = read_data(b.data, b.len, kind == SOUND_WAV ? 777 : 65536);
				CHECK(!g.why && (int)g.info.kind == kind && g.info.rate == 48000 && g.info.channels == channels && g.info.bits == bits && g.info.frames == FRAMES);
				CHECK(g.count == FRAMES && g.damaged == 0 && same(&g, 0, s, 0, FRAMES, channels, bits));
				free(g.s);
				buf_free(&b);
			}
			free(s);
		}
	}
}

static void check_damage(void)
{
	int32_t *const s = make(FRAMES, 2, 16);
	const struct sound sound = { .samples = s, .count = FRAMES * 2, .channels = 2, .bits = 16, .rate = 44100 };
	static const uint8_t tag[20] = { 'I', 'D', '3', 4, 0, 0, 0, 0, 0, 10 };
	struct buf b = { 0 };
	struct buf tagged = { 0 };
	struct got g;
	size_t lost = 0;
	uint8_t old;

	sound_flac(&b, &sound, 5);
	// One wrong byte in the middle: one block is silent.
	old = b.data[b.len / 2];
	b.data[b.len / 2] ^= 0x10;
	g = read_data(b.data, b.len, 1000);
	CHECK(!g.why && g.count == FRAMES && g.damaged == 1);
	while (lost < g.count && (g.s[2 * lost] != 0 || g.s[2 * lost + 1] != 0 || g.s[2 * lost + 2] != 0))
		lost++;
	CHECK(lost > 8000 && lost < 22000 && same(&g, 0, s, 0, lost, 2, 16) && same(&g, lost + 4096, s, lost + 4096, FRAMES - lost - 4096, 2, 16));
	free(g.s);
	b.data[b.len / 2] = old;
	// The last block
	b.data[b.len - 2] ^= 1;
	g = read_data(b.data, b.len, 1000);
	CHECK(g.damaged == 1 && g.count < FRAMES && FRAMES - g.count <= 4096);
	free(g.s);
	b.data[b.len - 2] ^= 1;
	// Cut off is not damaged.
	g = read_data(b.data, b.len / 2, 1000);
	CHECK(g.damaged == 0 && g.count > 8000 && g.count < 22000 && g.info.frames == FRAMES && same(&g, 0, s, 0, g.count, 2, 16));
	free(g.s);
	// Tags at both ends
	buf_add(&tagged, tag, 20);
	buf_add(&tagged, b.data, b.len);
	buf_add(&tagged, "TAG", 3);
	buf_add_zeros(&tagged, 125);
	g = read_data(tagged.data, tagged.len, 1000);
	CHECK(!g.why && g.count == FRAMES && g.damaged == 0 && same(&g, 0, s, 0, FRAMES, 2, 16));
	free(g.s);
	// A file that does not say how long it is
	tagged.data[20 + 21] &= 0xf0;
	memset(tagged.data + 20 + 22, 0, 4);
	g = read_data(tagged.data, tagged.len, 1000);
	CHECK(!g.why && g.info.frames == 0 && g.count == FRAMES && g.damaged == 0);
	free(g.s);
	buf_free(&b);
	buf_free(&tagged);
	free(s);
}

// A WAV file with a form of `form_len` bytes
static void wav(struct buf *b, const uint8_t *form, uint32_t form_len, uint32_t data_len, const void *data, size_t len)
{
	uint8_t n[4];

	b->len = 0;
	buf_add(b, "RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt ", 28);
	put_le32(n, form_len);
	buf_add(b, n, 4);
	buf_add(b, form, form_len);
	buf_add(b, "data", 4);
	put_le32(n, data_len);
	buf_add(b, n, 4);
	buf_add(b, data, len);
}

static bool gives(const struct buf *b, size_t count, const float *want)
{
	const struct got g = read_data(b->data, b->len, 100);
	const bool right = !g.why && g.count == count && memcmp(g.s, want, sizeof(float) * 2 * count) == 0;

	if (!right)
		printf("%s, %zu frames: %g %g %g %g\n", g.why ? g.why : "ok", g.count, (double)g.s[0], (double)g.s[1], (double)g.s[2], (double)g.s[3]);
	free(g.s);
	return right;
}

static void check_forms(void)
{
	uint8_t form[40] = { 1, 0, 2, 0, 0x44, 0xac, 0, 0, 0, 0, 0, 0, 4, 0, 16, 0 };
	static const uint8_t guid[14] = { 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71 };
	static const uint8_t two[] = { 0, 0x40, 0, 0xc0, 0, 0x20, 0, 0xe0, 9, 9 };
	static const float want[] = { 0.5f, -0.5f, 0.25f, -0.25f };
	const float floats[] = { 0.5f, -0.5f, 0.25f, NAN };
	const float g = 0.70710678f;
	struct buf b = { 0 };
	struct got got;

	// The length of the sound is right, unknown, and more than there is. What follows is not sound.
	wav(&b, form, 16, 8, two, 10);
	CHECK(gives(&b, 2, want));
	wav(&b, form, 16, UINT32_MAX, two, 8);
	CHECK(gives(&b, 2, want));
	got = read_data(b.data, b.len, 10);
	CHECK(got.info.frames == 0);
	free(got.s);
	wav(&b, form, 16, 800, two, 9);
	CHECK(gives(&b, 2, want));
	got = read_data(b.data, b.len, 10);
	CHECK(got.info.frames == 200);
	free(got.s);
	// 24 bits in 4 bytes, with the unused byte below
	form[12] = 8;
	form[14] = 24;
	wav(&b, form, 16, 8, "\0\0\0\x40\0\0\0\xc0", 8);
	CHECK(gives(&b, 1, want));
	// 8 bits, without a sign
	form[12] = 2;
	form[14] = 8;
	wav(&b, form, 16, 4, "\xc0\x40\xa0\x60", 4);
	CHECK(gives(&b, 2, want));
	// Floating point; what is no number is silent.
	form[0] = 3;
	form[12] = 8;
	form[14] = 32;
	wav(&b, form, 16, 16, floats, 16);
	CHECK(gives(&b, 2, (const float[]){ 0.5f, -0.5f, 0.25f, 0 }));
	// Another way to store sound is not for here.
	form[0] = 2;
	wav(&b, form, 16, 16, floats, 16);
	got = read_data(b.data, b.len, 10);
	CHECK(!got.why && got.info.kind == SOUND_OTHER && got.count == 0);
	free(got.s);
	// Four channels: left, right, and two at the back
	put_le16(form, 0xfffe);
	form[2] = 4;
	form[12] = 8;
	form[14] = 16;
	form[16] = 22;
	form[18] = 16;
	form[20] = 0x33;
	form[24] = 1;
	memcpy(form + 26, guid, 14);
	wav(&b, form, 40, 8, two, 8);
	CHECK(gives(&b, 1, (const float[]){ 0.5f + 0.25f * g, -0.5f - 0.25f * g }));
	form[2] = 0;
	wav(&b, form, 40, 8, two, 8);
	got = read_data(b.data, b.len, 10);
	CHECK(got.why && got.count == 0);
	free(got.s);
	wav(&b, form, 40, 8, two, 8);
	got = read_data(b.data, 50, 10);
	CHECK(got.why);
	free(got.s);
	buf_free(&b);
	got = read_data("something else", 14, 10);
	CHECK(!got.why && got.info.kind == SOUND_OTHER);
	free(got.s);
	got = read_data("", 0, 10);
	CHECK(!got.why && got.info.kind == SOUND_OTHER);
	free(got.s);
	remove(path);
	CHECK(sound_probe(path, &got.info));
}

//
// Apple Lossless, MP3 and AAC
//

// One number for all samples
static uint64_t sum_of(const struct got *g)
{
	uint64_t sum = 14695981039346656037u;

	for (size_t i = 0; i < g->count * 2 * sizeof(float); i++) {
		sum ^= ((const uint8_t *)g->s)[i];
		sum *= 1099511628211u;
	}
	return sum;
}

static void check_files(void)
{
	// (For Apple Lossless the sums are those of what ffmpeg reads, for the others those of symphonia 0.5.5; but that is
	// wrong for the last one, which was compared with ffmpeg.)
	static const struct {
		const uint8_t *data;
		size_t len;
		struct sound_info info;
		size_t count;
		uint64_t sum;
	} files[] = {
		{ alac_16, sizeof(alac_16), { SOUND_ALAC, 44100, 2, 16, 1323 }, 1323, 0x4f1cc4fa66e9fe83u },
		{ alac_24, sizeof(alac_24), { SOUND_ALAC, 44100, 2, 24, 1323 }, 1323, 0x4bbdedef2795546cu },
		{ alac_noise, sizeof(alac_noise), { SOUND_ALAC, 48000, 1, 16, 960 }, 960, 0xb834636a591a2afdu },
		{ mp3_1, sizeof(mp3_1), { SOUND_MP3, 44100, 2, 0, 6912 }, 6912, 0x12071ef3b2b6eecbu },
		{ mp3_2, sizeof(mp3_2), { SOUND_MP3, 22050, 1, 0, 5760 }, 5760, 0x4a3addeef410fb95u },
		{ aac_1, sizeof(aac_1), { SOUND_AAC, 44100, 2, 0, 6316 }, 7168, 0xdccd7dd05f1cfe62u },
		{ aac_2, sizeof(aac_2), { SOUND_AAC, 22050, 1, 0, 0 }, 6144, 0x07667d47f84b8139u },
		{ vorbis_1, sizeof(vorbis_1), { SOUND_VORBIS, 44100, 2, 0, 5376 }, 5376, 0x840b382b5d125acau },
		{ vorbis_2, sizeof(vorbis_2), { SOUND_VORBIS, 22050, 1, 0, 11025 }, 11264, 0x88c6d53d6e41c66du },
		{ vorbis_3, sizeof(vorbis_3), { SOUND_VORBIS, 44100, 3, 0, 4480 }, 4480, 0x6a89b06f2bb44b53u },
	};

	for (size_t i = 0; i < sizeof(files) / sizeof(files[0]); i++) {
		struct got g = read_data(files[i].data, files[i].len, 100 + 900 * i);

		CHECK(!g.why && g.info.kind == files[i].info.kind && g.info.rate == files[i].info.rate && g.info.channels == files[i].info.channels);
		CHECK(g.info.bits == files[i].info.bits && g.info.frames == files[i].info.frames && g.count == files[i].count);
		CHECK(g.damaged == 0 && sum_of(&g) == files[i].sum);
		free(g.s);
	}
}

// A page that is missing: what comes after it stays in its place.
static void check_page(void)
{
	const size_t from = 4055;
	const size_t to = 4370;
	struct got whole = read_data(vorbis_2, sizeof(vorbis_2), 1000);
	struct buf b = { 0 };
	struct got g;
	size_t first = 0;
	size_t last;

	buf_add(&b, vorbis_2, from);
	buf_add(&b, vorbis_2 + to, sizeof(vorbis_2) - to);
	g = read_data(b.data, b.len, 1000);
	CHECK(!g.why && g.damaged == 1 && g.count == whole.count);
	last = g.count;
	while (first < g.count && g.s[2 * first] == whole.s[2 * first])
		first++;
	while (last > first && g.s[2 * last - 1] == whole.s[2 * last - 1])
		last--;
	CHECK(first > 1000 && last > first && last - first < 3500);
	free(g.s);
	free(whole.s);
	buf_free(&b);
}

// Sets the sums of the pages right, so that what is wrong inside them is read.
static void sum_pages(uint8_t *s, size_t len)
{
	for (size_t at = 0; at + 27 <= len;) {
		uint8_t *const p = s + at;
		size_t size = 27u + p[26];
		uint32_t sum = 0;

		if (memcmp(p, "OggS", 4) != 0 || size > len - at)
			return;
		for (unsigned i = 0; i < p[26]; i++)
			size += p[27 + i];
		if (size > len - at)
			return;
		memset(p + 22, 0, 4);
		for (size_t i = 0; i < size; i++) {
			sum ^= (uint32_t)p[i] << 24;
			for (int k = 0; k < 8; k++)
				sum = sum << 1 ^ (sum >> 31 ? 0x04c11db7 : 0);
		}
		put_le32(p + 22, sum);
		at += size;
	}
}

// Files with a few wrong bytes must not do any harm.
static void check_random(void)
{
	int32_t *const s = make(3000, 2, 16);
	const struct sound sound = { .samples = s, .count = 6000, .channels = 2, .bits = 16, .rate = 44100 };
	uint32_t seed = 7;

	for (int kind = 0; kind < 13; kind++) {
		struct buf b = { 0 };

		if (kind == 0)
			sound_wav(&b, &sound);
		else if (kind == 1)
			sound_aiff(&b, &sound);
		else if (kind == 2)
			sound_flac(&b, &sound, 8);
		else if (kind == 3)
			buf_add(&b, alac_16, sizeof(alac_16));
		else if (kind == 4)
			buf_add(&b, alac_24, sizeof(alac_24));
		else if (kind == 5)
			buf_add(&b, alac_noise, sizeof(alac_noise));
		else if (kind == 6)
			buf_add(&b, mp3_1, sizeof(mp3_1));
		else if (kind == 7)
			buf_add(&b, mp3_2, sizeof(mp3_2));
		else if (kind == 8)
			buf_add(&b, aac_1, sizeof(aac_1));
		else if (kind == 9)
			buf_add(&b, aac_2, sizeof(aac_2));
		else if (kind == 10)
			buf_add(&b, vorbis_1, sizeof(vorbis_1));
		else if (kind == 11)
			buf_add(&b, vorbis_2, sizeof(vorbis_2));
		else
			buf_add(&b, vorbis_3, sizeof(vorbis_3));
		for (int i = 0; i < 1500; i++) {
			uint8_t *const copy = malloc(b.len);
			struct got g;

			memcpy(copy, b.data, b.len);
			for (int k = 0; k < 4; k++) {
				seed = seed * 1103515245 + 12345;
				// (Mostly at the start, where the lengths are)
				copy[(seed >> 8) % (kind < 3 && k < 3 ? 80 : b.len)] = (uint8_t)(seed >> 3);
			}
			if (kind > 9)
				sum_pages(copy, b.len);
			g = read_data(copy, b.len, 5000);
			free(g.s);
			free(copy);
		}
		buf_free(&b);
	}
	free(s);
}

int main(void)
{
	close(mkstemp(path));
	check_own();
	check_damage();
	check_forms();
	check_files();
	check_page();
	check_random();
	remove(path);
	printf("%s (reading sound)\n", failures ? "failed" : "ok");
	return failures != 0;
}
