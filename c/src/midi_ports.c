#define _POSIX_C_SOURCE 200809L

#include "midi_ports.h"

#include <alloca.h>
#include <errno.h>
#include <poll.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include <alsa/asoundlib.h>

#define CLIENT_NAME "recordbox"
#define LONGEST_MESSAGE (1u << 20)	// what is longer is left out
#define TRIES 4						// to send, when there is no room
#define WAIT_MS 5					// for room, each time

#define KINDS (SND_SEQ_PORT_TYPE_MIDI_GENERIC | SND_SEQ_PORT_TYPE_SYNTH | SND_SEQ_PORT_TYPE_APPLICATION)
#define OWN_KIND (SND_SEQ_PORT_TYPE_MIDI_GENERIC | SND_SEQ_PORT_TYPE_APPLICATION)

static snd_seq_t *open_client(int streams)
{
	snd_seq_t *seq;

	if (snd_seq_open(&seq, "default", streams, SND_SEQ_NONBLOCK) < 0)
		return NULL;
	snd_seq_set_client_name(seq, CLIENT_NAME);
	return seq;
}

//
// Finding ports
//

struct midi_finder {
	snd_seq_t *seq;
};

struct midi_finder *midi_finder_open(void)
{
	struct midi_finder *f = calloc(1, sizeof(*f));

	if (f)
		f->seq = open_client(SND_SEQ_OPEN_DUPLEX);
	if (f && !f->seq) {
		free(f);
		return NULL;
	}
	return f;
}

void midi_finder_close(struct midi_finder *f)
{
	if (f)
		snd_seq_close(f->seq);
	free(f);
}

static bool good_port(const snd_seq_port_info_t *p, unsigned capability)
{
	const unsigned has = snd_seq_port_info_get_capability(p);

	return (snd_seq_port_info_get_type(p) & KINDS) && (has & capability) == capability && !(has & SND_SEQ_PORT_CAP_NO_EXPORT);
}

// How many ports a client has for MIDI, in any direction
static size_t count_ports(snd_seq_t *seq, int client)
{
	snd_seq_port_info_t *p;
	size_t count = 0;

	snd_seq_port_info_alloca(&p);
	snd_seq_port_info_set_client(p, client);
	snd_seq_port_info_set_port(p, -1);
	while (snd_seq_query_next_port(seq, p) >= 0)
		count += good_port(p, SND_SEQ_PORT_CAP_READ | SND_SEQ_PORT_CAP_SUBS_READ) || good_port(p, SND_SEQ_PORT_CAP_WRITE | SND_SEQ_PORT_CAP_SUBS_WRITE);
	return count;
}

// A name can become that of a file.
static void add_name(struct buf *b, const char *name)
{
	const struct text t = text_trim((struct text){ name, strlen(name) });

	for (size_t i = 0; i < t.len; i++)
		buf_add_u8(b, t.s[i] == '/' || (uint8_t)t.s[i] < 0x20 ? '_' : (uint8_t)t.s[i]);
}

// The texts of the list are in `texts`, one after the other; only their lengths are known until it is complete.
static bool name_taken(const struct buf *ports, const struct buf *texts, struct text name)
{
	const struct midi_port *const list = (const struct midi_port *)(const void *)ports->data;
	const char *at = (const char *)texts->data;

	for (size_t i = 0; i < ports->len / sizeof(*list); i++) {
		if (text_equal((struct text){ at, list[i].name.len }, name))
			return true;
		at += list[i].name.len + list[i].old_name.len;
	}
	return false;
}

static void add_port(struct buf *ports, struct buf *texts, snd_seq_client_info_t *c, const snd_seq_port_info_t *p, bool only)
{
	const char *const client = snd_seq_client_info_get_name(c);
	const char *const own = snd_seq_port_info_get_name(p);
	const bool card = snd_seq_client_info_get_type(c) == SND_SEQ_KERNEL_CLIENT;
	struct midi_port one = { .place = { snd_seq_port_info_get_client(p), snd_seq_port_info_get_port(p) } };
	struct buf name = { 0 };
	char end[64];
	size_t len;

	add_name(&name, card && only ? client : own);
	if (!name.len)
		add_name(&name, client);
	len = name.len;
	for (unsigned n = 2; !name.failed && name_taken(ports, texts, buf_text(&name)); n++) {
		name.len = len;
		snprintf(end, sizeof(end), " %u", n);
		buf_add(&name, end, strlen(end));
	}
	one.name.len = name.len;
	buf_add(texts, name.data, name.len);
	if (name.failed)
		texts->failed = true;
	buf_free(&name);

	len = texts->len;
	buf_add(texts, client, strlen(client));
	buf_add_u8(texts, ':');
	buf_add(texts, own, strlen(own));
	snprintf(end, sizeof(end), " %d:%d", one.place.client, one.place.port);
	buf_add(texts, end, strlen(end));
	one.old_name.len = texts->len - len;
	buf_add(ports, &one, sizeof(one));
}

bool midi_find(struct midi_finder *f, enum midi_way way, struct midi_list *l)
{
	const unsigned capability = way == MIDI_FROM ? SND_SEQ_PORT_CAP_READ | SND_SEQ_PORT_CAP_SUBS_READ : SND_SEQ_PORT_CAP_WRITE | SND_SEQ_PORT_CAP_SUBS_WRITE;
	struct buf ports = { 0 };
	snd_seq_client_info_t *c;
	snd_seq_port_info_t *p;
	const char *at;
	int error;

	*l = (struct midi_list){ 0 };
	snd_seq_client_info_alloca(&c);
	snd_seq_port_info_alloca(&p);
	snd_seq_client_info_set_client(c, -1);
	while ((error = snd_seq_query_next_client(f->seq, c)) >= 0) {
		const int client = snd_seq_client_info_get_client(c);
		size_t count;

		// What is sent there comes back: the lights of a controller would press its buttons.
		if (client == SND_SEQ_CLIENT_SYSTEM || strcmp(snd_seq_client_info_get_name(c), "Midi Through") == 0)
			continue;
		count = count_ports(f->seq, client);
		snd_seq_port_info_set_client(p, client);
		snd_seq_port_info_set_port(p, -1);
		while (snd_seq_query_next_port(f->seq, p) >= 0) {
			if (good_port(p, capability))
				add_port(&ports, &l->texts, c, p, count == 1);
		}
	}
	if (error != -ENOENT || ports.failed || l->texts.failed) {
		buf_free(&ports);
		return false;
	}
	l->list = (struct midi_port *)(void *)ports.data;
	l->count = ports.len / sizeof(*l->list);
	at = (const char *)l->texts.data;
	for (size_t i = 0; i < l->count; i++) {
		l->list[i].name.s = at;
		at += l->list[i].name.len;
		l->list[i].old_name.s = at;
		at += l->list[i].old_name.len;
	}
	return true;
}

void midi_list_free(struct midi_list *l)
{
	free(l->list);
	buf_free(&l->texts);
	*l = (struct midi_list){ 0 };
}

//
// Our end of a connection
//

// Makes our port and connects it. Others can only see and use the port when it is not connected to one. `way` is the
// direction seen from us. Negative when it fails.
static int make_port(snd_seq_t *seq, const char *name, const struct midi_place *place, enum midi_way way, int queue)
{
	const unsigned use = way == MIDI_FROM ? SND_SEQ_PORT_CAP_WRITE : SND_SEQ_PORT_CAP_READ;
	const unsigned open = way == MIDI_FROM ? SND_SEQ_PORT_CAP_SUBS_WRITE : SND_SEQ_PORT_CAP_SUBS_READ;
	snd_seq_port_info_t *p;
	int port;

	snd_seq_port_info_alloca(&p);
	snd_seq_port_info_set_name(p, name);
	snd_seq_port_info_set_capability(p, place ? use | SND_SEQ_PORT_CAP_NO_EXPORT : use | open);
	snd_seq_port_info_set_type(p, OWN_KIND);
	snd_seq_port_info_set_midi_channels(p, 16);
	if (queue >= 0) {
		snd_seq_port_info_set_timestamping(p, 1);
		snd_seq_port_info_set_timestamp_real(p, 1);
		snd_seq_port_info_set_timestamp_queue(p, queue);
	}
	if (snd_seq_create_port(seq, p) < 0)
		return -1;
	port = snd_seq_port_info_get_port(p);
	if (place && (way == MIDI_FROM ? snd_seq_connect_from(seq, port, place->client, place->port) : snd_seq_connect_to(seq, port, place->client, place->port)) < 0)
		return -1;
	return port;
}

//
// Receiving
//

struct midi_in {
	snd_seq_t *seq;
	snd_midi_event_t *decoder;
	int queue;					// that gives the time; -1 when there is none
	midi_take *take;
	void *context;
	struct buf long_message;	// one that comes in parts
	bool too_long;
	struct pollfd *polls;		// the first is `stop`
	size_t poll_count;
	int stop[2];
	pthread_t thread;
	bool connected;				// to one port; else others connect to us
	atomic_bool lost;
};

static uint64_t time_of(const struct midi_in *in, const snd_seq_event_t *e)
{
	struct timespec now;

	if (in->queue >= 0 && snd_seq_ev_is_real(e))
		return (uint64_t)e->time.time.tv_sec * 1000000 + e->time.time.tv_nsec / 1000;
	clock_gettime(CLOCK_MONOTONIC, &now);
	return (uint64_t)now.tv_sec * 1000000 + (uint64_t)now.tv_nsec / 1000;
}

// A part of a long message, which begins with F0 and ends with F7
static void take_part(struct midi_in *in, const snd_seq_event_t *e)
{
	const uint8_t *const data = e->data.ext.ptr;
	const size_t len = e->data.ext.len;
	struct buf *const b = &in->long_message;

	if (!len)
		return;
	if (data[0] == 0xf0) {
		b->len = 0;
		in->too_long = false;
	} else if (!b->len) {
		return;
	}
	if (len > LONGEST_MESSAGE - b->len)
		in->too_long = true;
	if (!in->too_long)
		buf_add(b, data, len);
	if (data[len - 1] != 0xf7)
		return;
	if (!in->too_long && !b->failed)
		in->take(in->context, time_of(in, e), b->data, b->len);
	buf_free(b);
	*b = (struct buf){ 0 };
}

static void take_event(struct midi_in *in, const snd_seq_event_t *e)
{
	uint8_t data[12];
	long len;

	if (e->type == SND_SEQ_EVENT_PORT_UNSUBSCRIBED && in->connected)
		in->lost = true;
	if (e->type == SND_SEQ_EVENT_SYSEX) {
		take_part(in, e);
		return;
	}
	snd_midi_event_reset_decode(in->decoder);
	len = snd_midi_event_decode(in->decoder, data, sizeof(data), e);
	// (Other events tell of connections and such, and have no bytes.)
	if (len > 0)
		in->take(in->context, time_of(in, e), data, (size_t)len);
}

static void *receive(void *arg)
{
	struct midi_in *const in = arg;

	for (;;) {
		snd_seq_event_t *e = NULL;
		const int got = snd_seq_event_input(in->seq, &e);

		if (got >= 0) {
			if (e)
				take_event(in, e);
		} else if (got == -EAGAIN) {
			if (poll(in->polls, in->poll_count, -1) < 0 && errno != EINTR)
				break;
		} else if (got != -ENOSPC && got != -EINTR) {
			// (With ENOSPC, messages came faster than they were taken, and some are lost.)
			break;
		}
		// Also while messages keep coming
		if (poll(in->polls, 1, 0) > 0)
			break;
	}
	in->lost = true;
	return NULL;
}

static void start_queue(struct midi_in *in)
{
	in->queue = snd_seq_alloc_named_queue(in->seq, CLIENT_NAME);
	if (in->queue >= 0) {
		snd_seq_start_queue(in->seq, in->queue, NULL);
		snd_seq_drain_output(in->seq);
	}
}

static bool start_receiving(struct midi_in *in, const char *name, const struct midi_place *place)
{
	int count;

	if (pipe(in->stop) != 0) {
		in->stop[0] = in->stop[1] = -1;
		return false;
	}
	in->seq = open_client(SND_SEQ_OPEN_DUPLEX);
	if (!in->seq || snd_midi_event_new(sizeof(uint8_t[12]), &in->decoder) < 0)
		return false;
	// Each message with its first byte, also when it is the same as before
	snd_midi_event_no_status(in->decoder, 1);
	start_queue(in);
	count = snd_seq_poll_descriptors_count(in->seq, POLLIN);
	if (count < 0)
		return false;
	in->poll_count = (size_t)count + 1;
	in->polls = calloc(in->poll_count, sizeof(*in->polls));
	if (!in->polls)
		return false;
	in->polls[0] = (struct pollfd){ .fd = in->stop[0], .events = POLLIN };
	snd_seq_poll_descriptors(in->seq, in->polls + 1, (unsigned)count, POLLIN);
	if (make_port(in->seq, name, place, MIDI_FROM, in->queue) < 0)
		return false;
	return pthread_create(&in->thread, NULL, receive, in) == 0;
}

static void free_in(struct midi_in *in)
{
	if (in->seq) {
		if (in->queue >= 0)
			snd_seq_free_queue(in->seq, in->queue);
		// This takes its ports and connections away as well.
		snd_seq_close(in->seq);
	}
	if (in->decoder)
		snd_midi_event_free(in->decoder);
	for (size_t i = 0; i < 2; i++) {
		if (in->stop[i] >= 0)
			close(in->stop[i]);
	}
	free(in->polls);
	buf_free(&in->long_message);
	free(in);
}

struct midi_in *midi_in_open(const char *name, const struct midi_place *place, midi_take *take, void *context)
{
	struct midi_in *in = calloc(1, sizeof(*in));

	if (!in)
		return NULL;
	in->queue = -1;
	in->take = take;
	in->context = context;
	in->connected = place != NULL;
	if (!start_receiving(in, name, place)) {
		free_in(in);
		return NULL;
	}
	return in;
}

bool midi_in_lost(const struct midi_in *in)
{
	return in->lost;
}

void midi_in_close(struct midi_in *in)
{
	if (!in)
		return;
	// The thread waits for this. (Closing it is not enough: a program that was started may have the pipe too.)
	while (write(in->stop[1], "", 1) < 0 && errno == EINTR)
		;
	pthread_join(in->thread, NULL);
	free_in(in);
}

//
// Sending
//

struct midi_out {
	snd_seq_t *seq;
	snd_midi_event_t *encoder;
	size_t room;				// in the encoder
	int port;
};

struct midi_out *midi_out_open(const char *name, const struct midi_place *place)
{
	struct midi_out *out = calloc(1, sizeof(*out));

	if (!out)
		return NULL;
	out->port = -1;
	out->room = 32;
	out->seq = open_client(SND_SEQ_OPEN_OUTPUT);
	if (out->seq && snd_midi_event_new(out->room, &out->encoder) >= 0)
		out->port = make_port(out->seq, name, place, MIDI_TO, -1);
	if (out->port < 0) {
		midi_out_close(out);
		return NULL;
	}
	return out;
}

static bool send_event(struct midi_out *out, snd_seq_event_t *e)
{
	snd_seq_ev_set_source(e, (uint8_t)out->port);
	snd_seq_ev_set_subs(e);
	snd_seq_ev_set_direct(e);
	for (int i = 0; i < TRIES; i++) {
		struct pollfd p;
		const int error = snd_seq_event_output_direct(out->seq, e);

		if (error >= 0)
			return true;
		if (error != -EAGAIN || snd_seq_poll_descriptors(out->seq, &p, 1, POLLOUT) != 1)
			return false;
		// The messages before it are still on their way.
		poll(&p, 1, WAIT_MS);
	}
	return false;
}

bool midi_out_send(struct midi_out *out, const uint8_t *data, size_t len)
{
	if (len > LONGEST_MESSAGE)
		return false;
	if (len > out->room) {
		if (snd_midi_event_resize_buffer(out->encoder, len) < 0)
			return false;
		out->room = len;
	}
	snd_midi_event_reset_encode(out->encoder);
	while (len) {
		snd_seq_event_t e;
		long used;

		snd_seq_ev_clear(&e);
		used = snd_midi_event_encode(out->encoder, data, (long)len, &e);
		// What is no message, or not a whole one
		if (used <= 0 || e.type == SND_SEQ_EVENT_NONE || !send_event(out, &e))
			return false;
		data += used;
		len -= (size_t)used;
	}
	return true;
}

void midi_out_close(struct midi_out *out)
{
	if (!out)
		return;
	if (out->seq)
		snd_seq_close(out->seq);
	if (out->encoder)
		snd_midi_event_free(out->encoder);
	free(out);
}
