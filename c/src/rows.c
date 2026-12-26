#include "rows.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"

void rows_end(struct rows *r)
{
	buf_add(&r->ends, &r->data.len, sizeof(r->data.len));
	r->count++;
}

void rows_u16(struct rows *r, uint16_t v)
{
	uint8_t b[2];

	put_le16(b, v);
	buf_add(&r->data, b, sizeof(b));
}

void rows_u32(struct rows *r, uint32_t v)
{
	uint8_t b[4];

	put_le32(b, v);
	buf_add(&r->data, b, sizeof(b));
}

bool rows_finish(struct rows *r)
{
	size_t from = 0;

	if (r->data.failed || r->ends.failed)
		return false;
	r->list = calloc(r->count + 1, sizeof(*r->list));
	if (!r->list)
		return false;
	for (size_t i = 0; i < r->count; i++) {
		size_t end;

		memcpy(&end, r->ends.data + i * sizeof(end), sizeof(end));
		r->list[i] = (struct pdb_bytes){ r->data.data + from, end - from };
		from = end;
	}
	return true;
}

void rows_free(struct rows *r)
{
	buf_free(&r->data);
	buf_free(&r->ends);
	free(r->list);
}

