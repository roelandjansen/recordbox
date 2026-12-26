#include "contents.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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

// ---------------------------------------------------------------------------------------
// Player settings
// ---------------------------------------------------------------------------------------

static const struct text settings_folders[] = { { "/PIONEER/", 9 }, { "/.PIONEER/", 10 } };

static bool settings_path(struct buf *out, size_t folder, enum settings_file file)
{
	const char *name = settings_file_name(file);

	out->len = 0;
	buf_add(out, settings_folders[folder].s, settings_folders[folder].len);
	buf_add(out, name, strlen(name));
	return !out->failed;
}

void contents_settings(struct settings *s, bool found[SETTINGS_FILES], const char *root)
{
	struct drive d;
	struct buf path = { 0 };

	memset(found, 0, SETTINGS_FILES * sizeof(*found));
	const bool open = drive_open(&d, root);

	for (size_t i = 0; open && i < 2 * SETTINGS_FILES; i++) {
		const enum settings_file file = (enum settings_file)(i % SETTINGS_FILES);
		struct buf data = { 0 };

		if (!found[file] && settings_path(&path, i / SETTINGS_FILES, file) && drive_load(&d, (struct text){ (const char *)path.data, path.len }, &data))
			found[file] = settings_read(s, file, data.data, data.len);
		buf_free(&data);
	}
	buf_free(&path);
}

size_t contents_delete_settings(const char *root)
{
	struct drive d;
	struct buf path = { 0 };
	size_t count = 0;

	const bool open = drive_open(&d, root);

	for (size_t i = 0; open && i < 2 * SETTINGS_FILES; i++) {
		const enum settings_file file = (enum settings_file)(i % SETTINGS_FILES);

		if (file != SETTINGS_DEVICE && settings_path(&path, i / SETTINGS_FILES, file) && drive_remove(&d, (struct text){ (const char *)path.data, path.len }))
			count++;
	}
	buf_free(&path);
	return count;
}

bool contents_has_settings(const char *root)
{
	struct drive d;
	struct buf path = { 0 };
	bool found = false;
	uint64_t size;

	const bool open = drive_open(&d, root);

	for (size_t i = 0; open && !found && i < 2 * SETTINGS_FILES; i++) {
		const enum settings_file file = (enum settings_file)(i % SETTINGS_FILES);

		found = file != SETTINGS_DEVICE && settings_path(&path, i / SETTINGS_FILES, file) && drive_size(&d, (struct text){ (const char *)path.data, path.len }, &size);
	}
	buf_free(&path);
	return found;
}
