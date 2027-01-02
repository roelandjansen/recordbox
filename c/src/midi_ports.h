#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "text.h"

//
// The MIDI ports of controllers and of other programs, through the sequencer of ALSA. This needs the ALSA library.
//

// Where a port is, until it goes away
struct midi_place {
	int32_t client;
	int32_t port;
};

struct midi_port {
	struct midi_place place;
	// The name of the controller when it has one port, else that of the port. When more of them have the same name, the
	// second gets " 2" behind it, and so on.
	struct text name;
	// How the app named ports before: with the name of the client, the port and their numbers
	struct text old_name;
};

struct midi_list {
	struct midi_port *list;
	size_t count;
	struct buf texts;
};

enum midi_way {
	MIDI_FROM,					// ports that send to us
	MIDI_TO,					// ports that we can send to
};

// The one that looks for ports. NULL when the system has no MIDI.
struct midi_finder *midi_finder_open(void);
void midi_finder_close(struct midi_finder *f);

// All ports, in the order of their numbers, but for those of our own connections, and the one of the system that sends back
// what it gets. The list is to be freed in any case. When false, the finder does not work any more.
bool midi_find(struct midi_finder *f, enum midi_way way, struct midi_list *l);
void midi_list_free(struct midi_list *l);

//
// Connections. With `place` NULL they make a port that other programs can connect to, with the name `name`.
//

// Gets a whole message each time, with its time in microseconds from any moment. Called from a thread of its own.
typedef void midi_take(void *context, uint64_t time, const uint8_t *data, size_t len);

struct midi_in *midi_in_open(const char *name, const struct midi_place *place, midi_take *take, void *context);

// Whether the port went away, also when there is another with its number by now. It has to be closed then.
bool midi_in_lost(const struct midi_in *in);

// `take` is not called any more when this returns. NULL does nothing, here and below.
void midi_in_close(struct midi_in *in);

struct midi_out *midi_out_open(const char *name, const struct midi_place *place);

// Sends one or more whole messages. False when it did not take them all.
bool midi_out_send(struct midi_out *out, const uint8_t *data, size_t len);
void midi_out_close(struct midi_out *out);
