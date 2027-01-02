// MIDI ports, with a stand-in for those of the system

#define _POSIX_C_SOURCE 200809L

#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

#include "../src/midi_ports.h"
#include "fake_seq.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

struct got {
	pthread_mutex_t lock;
	size_t count;
	uint64_t time[8];
	size_t len[8];
	uint8_t data[8][1000];
};

static void take(void *context, uint64_t time, const uint8_t *data, size_t len)
{
	struct got *const g = context;

	pthread_mutex_lock(&g->lock);
	if (g->count < 8 && len <= sizeof(g->data[0])) {
		g->time[g->count] = time;
		g->len[g->count] = len;
		memcpy(g->data[g->count], data, len);
	}
	g->count++;
	pthread_mutex_unlock(&g->lock);
}

// Waits until there are so many, for up to two seconds.
static bool gets(struct got *g, size_t count)
{
	for (int i = 0; i < 2000; i++) {
		size_t now;

		pthread_mutex_lock(&g->lock);
		now = g->count;
		pthread_mutex_unlock(&g->lock);
		if (now >= count)
			return now == count;
		nanosleep(&(struct timespec){ .tv_nsec = 1000000 }, NULL);
	}
	return false;
}

static bool is(const struct got *g, size_t i, const void *data, size_t len)
{
	return g->len[i] == len && memcmp(g->data[i], data, len) == 0;
}

// The names of all ports, separated by "|"
static bool names(struct midi_finder *f, enum midi_way way, const char *want)
{
	char all[1000] = "";
	struct midi_list l;
	const bool done = midi_find(f, way, &l);

	for (size_t i = 0; i < l.count; i++)
		snprintf(all + strlen(all), sizeof(all) - strlen(all), "%s%.*s", i ? "|" : "", (int)l.list[i].name.len, l.list[i].name.s);
	midi_list_free(&l);
	if (strcmp(all, want) != 0)
		printf("%s instead of %s\n", all, want);
	return done && strcmp(all, want) == 0;
}

static void check_names(struct midi_finder *f)
{
	const int first = fake_seq_card("DDJ-400", "DDJ-400 MIDI 1");
	const int two = fake_seq_card("Big one", "Big one MIDI 1|Big one MIDI 2");
	const int other = fake_seq_card("DDJ-400", "DDJ-400 MIDI 1");
	const int odd = fake_seq_card("  A/B\x01 ", "x");
	struct midi_list l;

	CHECK(names(f, MIDI_FROM, "DDJ-400|Big one MIDI 1|Big one MIDI 2|DDJ-400 2|A_B_"));
	CHECK(names(f, MIDI_TO, "DDJ-400|Big one MIDI 1|Big one MIDI 2|DDJ-400 2|A_B_"));
	CHECK(midi_find(f, MIDI_FROM, &l) && text_equal(l.list[2].old_name, TEXT("Big one:Big one MIDI 2 20:1")));
	CHECK(l.list[2].place.client == two && l.list[2].place.port == 1);
	midi_list_free(&l);
	fake_seq_unplug(first);
	CHECK(names(f, MIDI_FROM, "Big one MIDI 1|Big one MIDI 2|DDJ-400|A_B_"));
	fake_seq_unplug(two);
	fake_seq_unplug(other);
	fake_seq_unplug(odd);
	CHECK(names(f, MIDI_FROM, ""));
}

static void check_card(struct midi_finder *f)
{
	static struct got g = { .lock = PTHREAD_MUTEX_INITIALIZER };
	static const uint8_t long_one[] = { 0xf0, 1, 2, 3, 4, 5, 0xf7 };
	const struct midi_place place = { fake_seq_card("Player", "Player MIDI 1"), 0 };
	const struct midi_place none = { 99, 0 };
	struct midi_in *in = midi_in_open("in", &place, take, &g);
	struct midi_out *out = midi_out_open("out", &place);
	uint8_t last[4];

	CHECK(in && out && fake_seq_connections() == 2 && fake_seq_queues() == 1);
	CHECK(!midi_in_lost(in));
	// Our own ends are not found.
	CHECK(names(f, MIDI_FROM, "Player") && names(f, MIDI_TO, "Player"));

	fake_seq_note(place.client, 0, 2, 0x0b, 0x7f);
	fake_seq_note(place.client, 0, 2, 0x0b, 0);
	CHECK(gets(&g, 2) && is(&g, 0, "\x92\x0b\x7f", 3) && is(&g, 1, "\x92\x0b\x00", 3) && g.time[1] >= g.time[0] && g.time[1] - g.time[0] < 1000000);
	// A long one in parts, with another between them, and one without its beginning
	fake_seq_long(place.client, 0, long_one + 3, 4);
	fake_seq_long(place.client, 0, long_one, 3);
	fake_seq_note(place.client, 0, 0, 1, 1);
	fake_seq_long(place.client, 0, long_one + 3, 4);
	CHECK(gets(&g, 4) && is(&g, 2, "\x90\x01\x01", 3) && is(&g, 3, long_one, sizeof(long_one)));

	CHECK(midi_out_send(out, (const uint8_t *)"\x91\x0c\x7f", 3) && fake_seq_got(place.client, last) == 1);
	CHECK(last[0] == 6 && last[1] == 1 && last[2] == 0x0c && last[3] == 0x7f);
	CHECK(midi_out_send(out, (const uint8_t *)"\x91\x0c\x7f\x92\x0d\x01", 6) && fake_seq_got(place.client, last) == 3 && last[2] == 0x0d);
	CHECK(midi_out_send(out, (const uint8_t *)"\xf0" "0123456789012345678901234567890123456789\xf7", 42) && fake_seq_got(place.client, last) == 4);
	CHECK(!midi_out_send(out, (const uint8_t *)"\x91\x0c", 2) && fake_seq_got(place.client, last) == 4);
	CHECK(midi_out_send(out, (const uint8_t *)"\xb0\x0c\x7f", 3) && fake_seq_got(place.client, last) == 5);

	fake_seq_unplug(place.client);
	// The same one again, with the same number
	CHECK(fake_seq_card("Player", "Player MIDI 1") == place.client);
	for (int i = 0; i < 2000 && !midi_in_lost(in); i++)
		nanosleep(&(struct timespec){ .tv_nsec = 1000000 }, NULL);
	CHECK(midi_in_lost(in) && g.count == 4);
	fake_seq_unplug(place.client);
	CHECK(fake_seq_connections() == 0);
	midi_out_send(out, (const uint8_t *)"\x91\x0c\x7f", 3);
	midi_in_close(in);
	midi_out_close(out);
	CHECK(!midi_in_open("in", &none, take, &g) && !midi_out_open("out", &none));
	CHECK(fake_seq_clients() == 1 && fake_seq_queues() == 0);
}

static void check_own_ports(struct midi_finder *f)
{
	static struct got g = { .lock = PTHREAD_MUTEX_INITIALIZER };
	struct midi_out *from = midi_out_open("Test controller", NULL);
	struct midi_list l;
	struct midi_in *in;

	CHECK(from && names(f, MIDI_FROM, "Test controller") && names(f, MIDI_TO, ""));
	CHECK(midi_find(f, MIDI_FROM, &l) && l.count == 1);
	in = midi_in_open("in", &l.list[0].place, take, &g);
	midi_list_free(&l);
	for (uint8_t i = 0; i < 8; i++)
		CHECK(midi_out_send(from, (const uint8_t[]){ 0xb0, i, i }, 3));
	CHECK(gets(&g, 8) && is(&g, 7, "\xb0\x07\x07", 3));
	midi_in_close(in);
	in = midi_in_open("Lights", NULL, take, &g);
	CHECK(names(f, MIDI_TO, "Lights"));
	midi_in_close(in);
	midi_out_close(from);
	midi_in_close(NULL);
	midi_out_close(NULL);
	CHECK(fake_seq_clients() == 1 && fake_seq_connections() == 0 && fake_seq_queues() == 0);
}

int main(void)
{
	struct midi_finder *const f = midi_finder_open();

	CHECK(f);
	if (f) {
		check_names(f);
		check_card(f);
		check_own_ports(f);
	}
	midi_finder_close(f);
	CHECK(fake_seq_clients() == 0);
	printf("%s (MIDI ports)\n", failures ? "failed" : "ok");
	return failures != 0;
}
