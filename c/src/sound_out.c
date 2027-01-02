#define _POSIX_C_SOURCE 200809L

#include "sound_out.h"

#include <alloca.h>
#include <errno.h>
#include <poll.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include <alsa/asoundlib.h>

#define MOST_CHANNELS 32
#define MOST_ERRORS 50			// one after the other, until it counts as lost

static const snd_pcm_format_t formats[SOUND_OUT_SAMPLES] = {
	[SOUND_OUT_FLOAT] = SND_PCM_FORMAT_FLOAT_LE,
	[SOUND_OUT_16] = SND_PCM_FORMAT_S16_LE,
	[SOUND_OUT_32] = SND_PCM_FORMAT_S32_LE,
	[SOUND_OUT_24] = SND_PCM_FORMAT_S24_LE,
	[SOUND_OUT_24_PACKED] = SND_PCM_FORMAT_S24_3LE,
};

static const uint32_t usual_rates[SOUND_OUT_RATES] = { 44100, 48000, 88200, 96000, 176400, 192000 };

struct sound_out {
	snd_pcm_t *pcm;
	struct sound_out_form form;
	enum sound_out_sample sample;
	size_t period;				// how many frames have to be free before they are filled
	void (*fill)(void *context, float *out, size_t frames);
	void *context;
	float *numbers;
	uint8_t *samples;
	struct pollfd *polls;		// the first is `stop`
	size_t poll_count;
	int stop[2];
	pthread_t thread;
	bool started;
	atomic_bool lost;
	atomic_uint late;
};

//
// Samples
//

size_t sound_out_bytes(enum sound_out_sample kind)
{
	return kind == SOUND_OUT_16 ? 2 : kind == SOUND_OUT_24_PACKED ? 3 : 4;
}

static float cut(float v)
{
	// (What is no number becomes silence.)
	return v >= 1 ? 1 : v <= -1 ? -1 : v == v ? v : 0;
}

void sound_out_convert(enum sound_out_sample kind, const float *from, size_t count, uint8_t *to)
{
	const size_t size = sound_out_bytes(kind);

	for (size_t i = 0; i < count; i++, to += size) {
		const double v = (double)cut(from[i]);
		uint32_t bits;

		if (kind == SOUND_OUT_FLOAT)
			memcpy(&bits, &from[i], sizeof(bits));
		else if (kind == SOUND_OUT_16)
			bits = (uint32_t)(int32_t)(v * 32767);
		else if (kind == SOUND_OUT_32)
			bits = (uint32_t)(int32_t)(v * 2147483647);
		else
			bits = (uint32_t)(int32_t)(v * 8388607);
		for (size_t k = 0; k < size; k++)
			to[k] = (uint8_t)(bits >> 8 * k);
	}
}

//
// What there is
//

static const char *real_name(const char *name)
{
	return name && *name ? name : "default";
}

static bool fail(struct buf *error, int code)
{
	const char *const text = code == -ENOENT || code == -ENODEV || code == -ENXIO ? "there is no such sound card, or it is not connected" :
		code == -EBUSY ? "another program is using this sound card" : snd_strerror(code);

	error->len = 0;
	buf_add(error, text, strlen(text));
	return false;
}

void sound_out_names(struct buf *out)
{
	void **hints = NULL;

	if (snd_device_name_hint(-1, "pcm", &hints) < 0)
		return;
	for (void **h = hints; *h; h++) {
		char *const name = snd_device_name_get_hint(*h, "NAME");
		char *const way = snd_device_name_get_hint(*h, "IOID");

		if (name && strcmp(name, "null") != 0 && !(way && strcmp(way, "Input") == 0)) {
			snd_pcm_t *pcm = NULL;
			const int code = snd_pcm_open(&pcm, name, SND_PCM_STREAM_PLAYBACK, SND_PCM_NONBLOCK);

			// (One that is in use is there too.)
			if (code >= 0 || code == -EBUSY)
				buf_add(out, name, strlen(name) + 1);
			if (code >= 0)
				snd_pcm_close(pcm);
		}
		free(name);
		free(way);
	}
	snd_device_name_free_hint(hints);
}

static bool can(snd_pcm_t *pcm, snd_pcm_hw_params_t *all, uint32_t channels, enum sound_out_sample sample)
{
	snd_pcm_hw_params_t *p;

	snd_pcm_hw_params_alloca(&p);
	snd_pcm_hw_params_copy(p, all);
	return snd_pcm_hw_params_set_format(pcm, p, formats[sample]) >= 0 && snd_pcm_hw_params_set_channels(pcm, p, channels) >= 0;
}

// Two channels if it can, else one, else as many as it has: some only have all of theirs at once.
static bool choose(snd_pcm_t *pcm, snd_pcm_hw_params_t *all, uint32_t *channels, enum sound_out_sample *sample)
{
	unsigned int least = 1;
	unsigned int most = 2;

	snd_pcm_hw_params_get_channels_min(all, &least);
	snd_pcm_hw_params_get_channels_max(all, &most);
	if (most > MOST_CHANNELS)
		most = MOST_CHANNELS;
	for (unsigned int i = 0; i < most + 2; i++) {
		const unsigned int n = i < 2 ? 2 - i : most + 2 - i;

		if (n < least || n > most)
			continue;
		for (int k = 0; k < SOUND_OUT_SAMPLES; k++) {
			if (!can(pcm, all, n, (enum sound_out_sample)k))
				continue;
			*channels = n;
			*sample = (enum sound_out_sample)k;
			return true;
		}
	}
	return false;
}

// Opens it and limits `p` to the channels and the sort of samples.
static int begin(const char *name, snd_pcm_t **pcm, snd_pcm_hw_params_t *p, uint32_t *channels, enum sound_out_sample *sample)
{
	int code = snd_pcm_open(pcm, real_name(name), SND_PCM_STREAM_PLAYBACK, SND_PCM_NONBLOCK);

	if (code < 0) {
		*pcm = NULL;
		return code;
	}
	code = snd_pcm_hw_params_any(*pcm, p);
	if (code >= 0)
		code = snd_pcm_hw_params_set_access(*pcm, p, SND_PCM_ACCESS_RW_INTERLEAVED);
	if (code >= 0 && !choose(*pcm, p, channels, sample))
		code = -EINVAL;
	if (code >= 0)
		code = snd_pcm_hw_params_set_format(*pcm, p, formats[*sample]);
	if (code >= 0)
		code = snd_pcm_hw_params_set_channels(*pcm, p, *channels);
	return code;
}

static uint32_t usual_rate(snd_pcm_t *pcm, snd_pcm_hw_params_t *p)
{
	unsigned int rate = 44100;

	if (snd_pcm_hw_params_test_rate(pcm, p, rate, 0) < 0)
		snd_pcm_hw_params_get_rate_max(p, &rate, NULL);
	return rate;
}

static uint32_t small(snd_pcm_uframes_t n)
{
	return n > UINT32_MAX ? UINT32_MAX : (uint32_t)n;
}

static void buffer_sizes(const snd_pcm_hw_params_t *p, uint32_t *least, uint32_t *most)
{
	snd_pcm_uframes_t a = 0;
	snd_pcm_uframes_t b = 0;

	snd_pcm_hw_params_get_buffer_size_min(p, &a);
	snd_pcm_hw_params_get_buffer_size_max(p, &b);
	*least = small(a);
	*most = small(b);
}

static void describe(snd_pcm_t *pcm, snd_pcm_hw_params_t *p, struct sound_out_offer *offer)
{
	offer->rate = usual_rate(pcm, p);
	for (size_t i = 0; i < SOUND_OUT_RATES; i++) {
		if (snd_pcm_hw_params_test_rate(pcm, p, usual_rates[i], 0) >= 0)
			offer->rates[offer->rate_count++] = usual_rates[i];
	}
	buffer_sizes(p, &offer->buffer_least, &offer->buffer_most);
}

bool sound_out_ask(const char *name, struct sound_out_offer *offer, struct buf *error)
{
	snd_pcm_hw_params_t *p;
	snd_pcm_t *pcm;
	enum sound_out_sample sample = SOUND_OUT_FLOAT;
	int code;

	snd_pcm_hw_params_alloca(&p);
	*offer = (struct sound_out_offer){ 0 };
	code = begin(name, &pcm, p, &offer->channels, &sample);
	if (code >= 0)
		describe(pcm, p, offer);
	if (pcm)
		snd_pcm_close(pcm);
	return code >= 0 || fail(error, code);
}

//
// Opening
//

static int set_buffer(snd_pcm_t *pcm, snd_pcm_hw_params_t *p, uint32_t buffer)
{
	unsigned int period_time = 25000;
	unsigned int buffer_time = 100000;
	snd_pcm_uframes_t frames = buffer;
	snd_pcm_uframes_t period = buffer / 4 ? buffer / 4 : 1;
	uint32_t least;
	uint32_t most;
	int code;

	buffer_sizes(p, &least, &most);
	if (buffer && buffer >= least && buffer <= most) {
		code = snd_pcm_hw_params_set_period_size_near(pcm, p, &period, NULL);
		return code < 0 ? code : snd_pcm_hw_params_set_buffer_size_near(pcm, p, &frames);
	}
	code = snd_pcm_hw_params_set_period_time_near(pcm, p, &period_time, NULL);
	return code < 0 ? code : snd_pcm_hw_params_set_buffer_time_near(pcm, p, &buffer_time, NULL);
}

// It starts by itself when all but one period is filled, and wakes the thread when there is room for a period.
static int set_waking(struct sound_out *o)
{
	snd_pcm_sw_params_t *p;
	snd_pcm_uframes_t buffer = 0;
	snd_pcm_uframes_t period = 0;
	int code = snd_pcm_get_params(o->pcm, &buffer, &period);

	snd_pcm_sw_params_alloca(&p);
	if (code < 0)
		return code;
	if (!buffer || !period || buffer > UINT32_MAX)
		return -EINVAL;
	o->form.buffer = (uint32_t)buffer;
	o->period = period;
	code = snd_pcm_sw_params_current(o->pcm, p);
	if (code >= 0)
		code = snd_pcm_sw_params_set_avail_min(o->pcm, p, period);
	if (code >= 0)
		code = snd_pcm_sw_params_set_start_threshold(o->pcm, p, buffer > period ? buffer - period : 1);
	return code < 0 ? code : snd_pcm_sw_params(o->pcm, p);
}

static int set_up(struct sound_out *o, const char *name, uint32_t rate, uint32_t buffer, struct sound_out_offer *offer)
{
	snd_pcm_hw_params_t *p;
	unsigned int near;
	int code;

	snd_pcm_hw_params_alloca(&p);
	code = begin(name, &o->pcm, p, &o->form.channels, &o->sample);
	if (code < 0)
		return code;
	offer->channels = o->form.channels;
	describe(o->pcm, p, offer);
	near = rate && snd_pcm_hw_params_test_rate(o->pcm, p, rate, 0) >= 0 ? rate : offer->rate;
	code = snd_pcm_hw_params_set_rate_near(o->pcm, p, &near, NULL);
	if (code >= 0)
		code = set_buffer(o->pcm, p, buffer);
	if (code >= 0)
		code = snd_pcm_hw_params(o->pcm, p);
	if (code >= 0)
		code = set_waking(o);
	if (code >= 0)
		code = snd_pcm_prepare(o->pcm);
	if (code < 0)
		return code;
	o->form.rate = near;
	o->form.bits = o->sample == SOUND_OUT_16 ? 16 : o->sample == SOUND_OUT_24 || o->sample == SOUND_OUT_24_PACKED ? 24 : 32;
	code = snd_pcm_poll_descriptors_count(o->pcm);
	if (code <= 0)
		return code < 0 ? code : -EINVAL;
	o->poll_count = (size_t)code;
	o->polls = calloc(o->poll_count + 1, sizeof(*o->polls));
	o->numbers = calloc((size_t)o->form.buffer * o->form.channels, sizeof(*o->numbers));
	o->samples = calloc((size_t)o->form.buffer * o->form.channels, sound_out_bytes(o->sample));
	if (!o->polls || !o->numbers || !o->samples)
		return -ENOMEM;
	return pipe(o->stop) ? -errno : 0;
}

struct sound_out *sound_out_open(const char *name, uint32_t rate, uint32_t buffer, struct sound_out_form *form, struct sound_out_offer *offer,
	struct buf *error)
{
	struct sound_out *const o = calloc(1, sizeof(*o));
	int code;

	if (!o) {
		fail(error, -ENOMEM);
		return NULL;
	}
	o->stop[0] = o->stop[1] = -1;
	*offer = (struct sound_out_offer){ 0 };
	code = set_up(o, name, rate, buffer, offer);
	if (code < 0) {
		sound_out_close(o);
		fail(error, code);
		return NULL;
	}
	*form = o->form;
	return o;
}

//
// Playing
//

static void rest(long ms)
{
	nanosleep(&(struct timespec){ .tv_nsec = ms * 1000000 }, NULL);
}

// Makes it ready again when the sound came too late, or the computer slept. 0, or what is wrong.
static int again(struct sound_out *o, int code)
{
	if (code == -EAGAIN || code == -EINTR)
		return 0;
	if (code == -EPIPE) {
		atomic_fetch_add(&o->late, 1);
		return snd_pcm_prepare(o->pcm);
	}
	if (code == -ESTRPIPE) {
		code = snd_pcm_resume(o->pcm);
		if (code == -EAGAIN) {
			rest(50);
			return 0;
		}
		return code < 0 ? snd_pcm_prepare(o->pcm) : 0;
	}
	return code;
}

static int play(struct sound_out *o, size_t frames)
{
	const size_t size = o->form.channels * sound_out_bytes(o->sample);
	const size_t count = frames * o->form.channels;

	memset(o->numbers, 0, count * sizeof(*o->numbers));
	o->fill(o->context, o->numbers, frames);
	sound_out_convert(o->sample, o->numbers, count, o->samples);
	for (size_t done = 0, tries = 0; done < frames;) {
		const snd_pcm_sframes_t n = snd_pcm_writei(o->pcm, o->samples + done * size, frames - done);
		int code;

		if (n > 0) {
			done += (size_t)n;
			continue;
		}
		// (What does not go in now is left out, rather than waiting for it forever.)
		if (++tries > 20)
			return n < 0 && n != -EAGAIN ? (int)n : 0;
		code = again(o, (int)n);
		if (code < 0)
			return code;
		if (n == 0 || n == -EAGAIN)
			snd_pcm_wait(o->pcm, 20);
	}
	return 0;
}

// Waits until there is room, and fills it. 0, or what is wrong; `stop` when it has to end.
static int turn(struct sound_out *o, bool *stop)
{
	unsigned short events = 0;
	snd_pcm_sframes_t room;
	int code;

	o->polls[0] = (struct pollfd){ .fd = o->stop[0], .events = POLLIN };
	code = snd_pcm_poll_descriptors(o->pcm, o->polls + 1, (unsigned int)o->poll_count);
	if (code < 0)
		return code;
	// (Some stop without a word when their plug is pulled, so it never waits for long.)
	code = poll(o->polls, (nfds_t)o->poll_count + 1, 1000);
	if (code < 0)
		return errno == EINTR ? 0 : -errno;
	if (o->polls[0].revents) {
		*stop = true;
		return 0;
	}
	if (snd_pcm_state(o->pcm) == SND_PCM_STATE_DISCONNECTED)
		return -ENODEV;
	if (code > 0) {
		code = snd_pcm_poll_descriptors_revents(o->pcm, o->polls + 1, (unsigned int)o->poll_count, &events);
		if (code < 0)
			return code;
		if (!(events & (POLLOUT | POLLERR | POLLHUP | POLLNVAL)))
			return 0;
	}
	room = snd_pcm_avail(o->pcm);
	if (room < 0)
		return again(o, (int)room);
	if ((size_t)room < o->period)
		return events & (POLLERR | POLLHUP | POLLNVAL) ? -EIO : 0;
	return play(o, (size_t)room < o->form.buffer ? (size_t)room : o->form.buffer);
}

static void *run(void *context)
{
	struct sound_out *const o = context;
	bool stop = false;
	int errors = 0;

	while (!stop) {
		const int code = turn(o, &stop);

		if (code >= 0) {
			errors = 0;
			continue;
		}
		if (code == -ENODEV || ++errors == MOST_ERRORS) {
			atomic_store(&o->lost, true);
			break;
		}
		rest(10);
		// (When this does not help either, the next turn says so.)
		if (code == -EIO || code == -EBADFD)
			snd_pcm_prepare(o->pcm);
	}
	return NULL;
}

bool sound_out_start(struct sound_out *o, void (*fill)(void *context, float *out, size_t frames), void *context)
{
	o->fill = fill;
	o->context = context;
	o->started = pthread_create(&o->thread, NULL, run, o) == 0;
	return o->started;
}

bool sound_out_lost(const struct sound_out *o)
{
	return atomic_load(&o->lost);
}

uint32_t sound_out_late(const struct sound_out *o)
{
	return atomic_load(&o->late);
}

void sound_out_close(struct sound_out *o)
{
	if (!o)
		return;
	if (o->started) {
		// (It also looks at this once in a second when nothing can be written.)
		close(o->stop[1]);
		o->stop[1] = -1;
		pthread_join(o->thread, NULL);
	}
	if (o->pcm) {
		snd_pcm_drop(o->pcm);
		snd_pcm_close(o->pcm);
	}
	for (int i = 0; i < 2; i++) {
		if (o->stop[i] >= 0)
			close(o->stop[i]);
	}
	free(o->polls);
	free(o->numbers);
	free(o->samples);
	free(o);
}
