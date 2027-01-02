#pragma once

#include <stddef.h>
#include <stdint.h>

//
// Stands in for the MIDI sequencer of the system, /dev/snd/seq, within one program, for computers without it. The ALSA
// library then works as usual. It is built into a test, or comes before a program with LD_PRELOAD.
//
// Cards are there from the start when FAKE_SEQ_CARDS names them: "Card|Port 1|Port 2;Another card|Its port".
//

// Gives the number of its client. The names of the ports are separated by "|".
int fake_seq_card(const char *name, const char *ports);

// As when its plug is pulled
void fake_seq_unplug(int client);

// What a card sends, as the number of one of ALSA's events, and with its bytes for a long one
void fake_seq_note(int client, int port, uint8_t channel, uint8_t note, uint8_t velocity);
void fake_seq_long(int client, int port, const void *data, size_t len);

// How many events a card got, and the last of them: its type, channel, note and velocity
size_t fake_seq_got(int client, uint8_t last[4]);

// How many clients, connections and queues there are, to see that nothing is left over.
size_t fake_seq_clients(void);
size_t fake_seq_connections(void);
size_t fake_seq_queues(void);
