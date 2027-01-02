// Playing sound, with sound cards that only ALSA knows: one that writes a file and ones that play into nothing

#define _POSIX_C_SOURCE 200809L

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include "../src/sound_out.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static const char cards[] =
	"defaults.namehint.extended on\n"
	"pcm.null { type null hint { show on description \"nothing\" } }\n"
	"pcm.default { type file slave.pcm null file \"%s\" format raw hint { show on description \"a file\" } }\n"
	"pcm.old { type linear slave { pcm null format S16_LE } hint { show on description \"no float\" } }\n"
	"pcm.four { type multi slaves { a { pcm null channels 4 } } bindings { 0 { slave a channel 0 } 1 { slave a channel 1 } 2 { slave a channel 2 } 3 { slave a channel 3 } } hint { show on description \"four\" } }\n"
	"pcm.broken { type hw card 29 hint { show on description \"not there\" } }\n";

struct counted {
	size_t frames;
	size_t most;
	size_t calls;
	uint32_t channels;
};

// The numbers of the samples, up to 100000, and then silence
static void count_up(void *context, float *out, size_t frames)
{
	struct counted *const c = context;

	for (size_t i = 0; i < frames * c->channels; i++) {
		const size_t n = c->frames * c->channels + i;

		CHECK(out[i] == 0);
		out[i] = n < 100000 ? (float)n / 100000 : 0;
	}
	c->frames += frames;
	c->most = frames > c->most ? frames : c->most;
	c->calls++;
}

static void rest(long ms)
{
	nanosleep(&(struct timespec){ .tv_nsec = ms * 1000000 }, NULL);
}

static bool listed(const struct buf *names, const char *name)
{
	for (size_t i = 0; i < names->len; i += strlen((const char *)names->data + i) + 1) {
		if (strcmp((const char *)names->data + i, name) == 0)
			return true;
	}
	return false;
}

static void check_asking(void)
{
	struct sound_out_offer o;
	struct buf names = { 0 };
	struct buf error = { 0 };

	sound_out_names(&names);
	CHECK(listed(&names, "default") && listed(&names, "old") && listed(&names, "four") && !listed(&names, "null") && !listed(&names, "broken"));
	CHECK(sound_out_ask(NULL, &o, &error) && o.rate == 44100 && o.channels == 2 && o.rate_count == SOUND_OUT_RATES && o.rates[5] == 192000 && o.buffer_most > o.buffer_least);
	CHECK(sound_out_ask("old", &o, &error) && o.channels == 2);
	CHECK(sound_out_ask("four", &o, &error) && o.channels == 4);
	CHECK(!error.len && !sound_out_ask("broken", &o, &error) && error.len > 10);
	CHECK(!sound_out_ask("nobody has this", &o, &error) && error.len > 10);
	buf_free(&names);
	buf_free(&error);
}

static void check_playing(const char *name, uint32_t rate, uint32_t buffer, uint32_t channels, uint32_t bits)
{
	struct sound_out_form form = { 0 };
	struct sound_out_offer offer;
	struct counted c = { 0 };
	struct buf error = { 0 };
	struct sound_out *const o = sound_out_open(name, rate, buffer, &form, &offer, &error);
	size_t frames;

	CHECK(o && form.channels == channels && form.bits == bits && form.rate == (rate ? rate : 44100) && (!buffer || form.buffer == buffer));
	if (!o)
		return;
	c.channels = form.channels;
	CHECK(offer.channels == channels && offer.rate_count == SOUND_OUT_RATES && offer.buffer_most > 2048);
	CHECK(sound_out_start(o, count_up, &c));
	rest(60);
	CHECK(!sound_out_lost(o));
	sound_out_close(o);
	frames = c.frames;
	rest(5);
	CHECK(c.frames == frames && frames * channels > 100000 && c.most <= form.buffer && c.calls > 1);
	buf_free(&error);
}

static void check_file(const char *path)
{
	FILE *const f = fopen(path, "rb");
	float v;
	size_t n = 0;

	CHECK(f);
	if (!f)
		return;
	while (n < 100000 && fread(&v, sizeof(v), 1, f) == 1 && v == (float)n / 100000)
		n++;
	CHECK(n == 100000);
	fclose(f);
}

static void check_samples(void)
{
	static const float from[] = { 0, 1, -1, 2, -7, 0.5f, -0.5f };
	float nan;
	uint8_t to[7 * 4];
	int16_t a[7];
	int32_t b[7];
	float c[7];

	sound_out_convert(SOUND_OUT_FLOAT, from, 7, to);
	memcpy(c, to, sizeof(c));
	CHECK(memcmp(c, from, sizeof(c)) == 0);
	sound_out_convert(SOUND_OUT_16, from, 7, to);
	memcpy(a, to, sizeof(a));
	CHECK(a[0] == 0 && a[1] == 32767 && a[2] == -32767 && a[3] == 32767 && a[4] == -32767 && a[5] == 16383 && a[6] == -16383);
	sound_out_convert(SOUND_OUT_32, from, 7, to);
	memcpy(b, to, sizeof(b));
	CHECK(b[0] == 0 && b[1] == INT32_MAX && b[2] == -INT32_MAX && b[3] == INT32_MAX && b[5] == 1073741823);
	sound_out_convert(SOUND_OUT_24, from, 7, to);
	memcpy(b, to, sizeof(b));
	CHECK(b[1] == 8388607 && b[4] == -8388607 && b[5] == 4194303);
	sound_out_convert(SOUND_OUT_24_PACKED, from, 7, to);
	CHECK(to[3] == 0xff && to[4] == 0xff && to[5] == 0x7f && to[6] == 1 && to[7] == 0 && to[8] == 0x80);
	memcpy(&nan, &(uint32_t){ 0x7fc00000 }, sizeof(nan));
	sound_out_convert(SOUND_OUT_16, &nan, 1, to);
	CHECK(to[0] == 0 && to[1] == 0);
}

int main(void)
{
	char folder[] = "/tmp/sound_out_XXXXXX";
	char config[64];
	char sound[64];
	FILE *f;

	if (!mkdtemp(folder))
		return 1;
	snprintf(config, sizeof(config), "%s/asound.conf", folder);
	snprintf(sound, sizeof(sound), "%s/sound", folder);
	f = fopen(config, "w");
	if (!f)
		return 1;
	fprintf(f, cards, sound);
	fclose(f);
	setenv("ALSA_CONFIG_PATH", config, 1);

	check_samples();
	check_asking();
	check_playing(NULL, 0, 0, 2, 32);
	check_file(sound);
	check_playing("default", 96000, 512, 2, 32);
	check_playing("old", 48000, 0, 2, 16);
	check_playing("four", 0, 256, 4, 32);
	sound_out_close(NULL);
	unlink(sound);
	unlink(config);
	rmdir(folder);
	printf("%s (sound output)\n", failures ? "failed" : "ok");
	return failures != 0;
}
