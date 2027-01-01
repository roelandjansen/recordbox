#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "database.h"
#include "text.h"

//
// The samples of the sampler and their lists, in the library on the computer. Lists and changes work as in
// database.h and database_write.h.
//

enum db_sample_mode {
	DB_ONE_SHOT = 0,
	DB_LOOP = 1,
	DB_NORMAL = 2,
};

struct db_sample {
	int64_t id;
	int64_t mode;			// enum db_sample_mode
	int64_t bpm;			// 100 is 1 BPM; 0 when it is not known
	int64_t track;			// that it was made from; 0 without one
	int64_t place;			// the id of its place in a list; 0 outside one
	double duration;		// s
	struct text path;
	struct text name;
};

// By name.
struct sqlite3_stmt *db_samples(struct sqlite3 *db);

// Those of a list, in its order. One can be there twice.
struct sqlite3_stmt *db_samples_of(struct sqlite3 *db, int64_t list);

enum db_step db_next_sample(struct sqlite3_stmt *rows, struct db_sample *s);

// The id of the sample with this file. Adds `s` when there is none; its id and place are not used.
bool db_add_sample(struct sqlite3 *db, const struct db_sample *s, int64_t *id, struct buf *error);

// `bpm` is for a loop that has none yet.
bool db_set_sample_length(struct sqlite3 *db, int64_t id, double duration, int64_t bpm, struct buf *error);

bool db_set_sample_modes(struct sqlite3 *db, const int64_t *samples, size_t count, int64_t mode, struct buf *error);

// Of the samples that were made from these tracks.
bool db_set_track_modes(struct sqlite3 *db, const int64_t *tracks, size_t count, int64_t mode, struct buf *error);

//
// Lists of samples, and folders of lists
//

struct db_sampler_list {
	int64_t id;
	int64_t parent;			// the folder; 0 for none
	int64_t seq;
	int64_t kind;			// 2: list, 3: folder
	struct text name;
};

struct sqlite3_stmt *db_sampler_lists(struct sqlite3 *db);
enum db_step db_next_sampler_list(struct sqlite3_stmt *rows, struct db_sampler_list *l);

// The name itself, or else "name(1)", "name(2)" and so on: the first that is not used in this folder.
bool db_free_list_name(struct sqlite3 *db, int64_t parent, struct text name, struct buf *out);

// Behind the others in `parent`.
bool db_add_sampler_list(struct sqlite3 *db, int64_t parent, struct text name, int64_t kind, int64_t *id, struct buf *error);

bool db_rename_sampler_list(struct sqlite3 *db, int64_t id, struct text name, struct buf *error);

// With everything in it. The samples stay.
bool db_delete_sampler_list(struct sqlite3 *db, int64_t id, struct buf *error);

bool db_is_in_sampler_list(struct sqlite3 *db, int64_t list, int64_t sample);

// Behind the others.
bool db_add_to_sampler_list(struct sqlite3 *db, int64_t list, const int64_t *samples, size_t count, struct buf *error);

// `places` are those of struct db_sample.
bool db_remove_from_sampler_list(struct sqlite3 *db, int64_t list, const int64_t *places, size_t count, struct buf *error);

//
// Packs of samples
//

// Keeps the grid that a pack gives for a sample, as JSON, with the size and the time of its file. Removes the
// one it has when `json.s` is NULL, or when there is no such file.
bool db_set_pack_grid(struct sqlite3 *db, int64_t sample, struct text path, struct text json, struct buf *error);

// The grid of the sample with this file. Empty when there is none, or when the file was changed.
bool db_pack_grid(struct sqlite3 *db, struct text path, struct buf *json, struct buf *error);

// The folder that was made for the pack in this folder of the computer. False when there is none (any more).
bool db_pack_list(struct sqlite3 *db, struct text folder, int64_t *list);
bool db_set_pack_list(struct sqlite3 *db, struct text folder, int64_t list, struct buf *error);

// The newest list with this name, of those that came with the pack of this name and have samples.
bool db_list_of_pack(struct sqlite3 *db, struct text pack, struct text name, int64_t *list);
