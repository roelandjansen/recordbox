#include "contents.h"

#include <stdio.h>
#include <stdlib.h>

#include "records.h"

static bool read_sources(struct drive_contents *c, const struct drive *d)
{
	struct records sources = { 0 };

	c->sources = calloc(c->lib.track_count + 1, sizeof(*c->sources));
	if (!c->sources)
		return false;
	records_load(&sources, &c->lib, d, TEXT(RECORDS_SOURCES), RECORD_TEXTS);
	for (size_t i = 0; i < c->lib.track_count && !c->lib.failed; i++) {
		const struct text *source = records_find(&sources, c->lib.tracks[i].file_path);

		if (source)
			c->sources[i] = *source;
	}
	records_free(&sources);
	return !c->lib.failed;
}

bool contents_read(struct drive_contents *c, const char *root)
{
	struct drive *d = calloc(1, sizeof(*d));

	*c = (struct drive_contents){ 0 };
	if (!d) {
		snprintf(c->error, sizeof(c->error), "out of memory");
		return false;
	}

	bool ok = drive_open(d, root) && drive_read(d, &c->lib);
	if (!ok)
		snprintf(c->error, sizeof(c->error), "%s", d->error);
	else if (!read_sources(c, d))
		ok = snprintf(c->error, sizeof(c->error), "out of memory") < 0;
	drive_end(d);
	free(d);
	return ok;
}

void contents_free(struct drive_contents *c)
{
	library_free(&c->lib);
	free(c->sources);
	c->sources = NULL;
}
