#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "database.h"
#include "text.h"

//
// The keys that two ways of analysis found, the parts of a track that are censored, and the gain, in the library on
// the computer. Lists and changes work as in database.h and database_write.h.
//

//
// Keys
//

// Keys are 0 to 23, or -1.
struct db_keys {
	int64_t track;
	int32_t standard;
	int32_t enhanced;
	double sure;			// how sure Enhanced is, 0 to 1
	int32_t pitch;			// that of the check at 12 pitches
	double pitch_sure;		// NaN without that check
	bool applied;			// the track got the key that was chosen
};

// Those found with this version of the network. None when Enhanced was never used.
struct sqlite3_stmt *db_keys(struct sqlite3 *db, struct text network);
enum db_step db_next_keys(struct sqlite3_stmt *rows, struct db_keys *k);

// Those of one track, whatever the version of the network, which is added to `network`. DB_END when it has none.
enum db_step db_keys_of(struct sqlite3 *db, int64_t track, struct db_keys *k, struct buf *network);

bool db_set_keys(struct sqlite3 *db, const struct db_keys *k, struct text network, struct buf *error);

// Only when there can be some: the first db_set_keys() makes their table.
bool db_delete_keys(struct sqlite3 *db, int64_t track, struct buf *error);

struct db_key_change {
	int64_t track;
	int32_t from;
	int32_t to;
	bool done;
};

// Gives tracks another key, and saves the setting "prefs" with it unless `prefs.s` is NULL. `done` tells whether
// a track got it: not when it has another key than `from` by now, or one that the user or a file gave, or is locked.
bool db_change_keys(struct sqlite3 *db, struct db_key_change *changes, size_t count, struct text prefs, struct buf *error);

//
// Parts that are censored. Whether a track uses them is in DB_CENSOR_STATE (database.h).
//

struct db_censor {
	int64_t id;
	double start;			// ms
	double end;
	struct text beats;		// of each effect
};

// By start.
struct sqlite3_stmt *db_censors(struct sqlite3 *db, int64_t track);
enum db_step db_next_censor(struct sqlite3_stmt *rows, struct db_censor *c);

bool db_add_censor(struct sqlite3 *db, int64_t track, const struct db_censor *c, int64_t *id, struct buf *error);

// Changes all of the one with this id.
bool db_change_censor(struct sqlite3 *db, const struct db_censor *c, struct buf *error);

bool db_delete_censor(struct sqlite3 *db, int64_t id, struct buf *error);
bool db_set_censor_state(struct sqlite3 *db, int64_t track, bool on, int64_t effect, struct buf *error);

//
// Gain
//

// Adds this many dB to the gain of all tracks that were analysed, also of those that were removed.
bool db_add_to_gains(struct sqlite3 *db, double db_more, struct buf *error);
