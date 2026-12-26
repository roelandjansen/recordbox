#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "buf.h"
#include "pdb.h"

//
// Rows of a table while they are being made: their bytes one after the other. A zeroed struct
// is an empty list. A failed allocation shows in rows_finish().
//

struct rows {
	struct buf data;
	struct buf ends;		// size_t: where each row ends in `data`
	struct pdb_bytes *list;		// made by rows_finish()
	size_t count;
};

// Ends the row whose bytes were added to `data`.
void rows_end(struct rows *r);

void rows_u16(struct rows *r, uint16_t v);
void rows_u32(struct rows *r, uint32_t v);

bool rows_finish(struct rows *r);
void rows_free(struct rows *r);
