#include "edits.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "change.h"

// FAT has times of two seconds.
#define MARGIN INT64_C(2000000000)

// Whether a file can have been changed after the export; if that is not known it can.
static bool changed_since(const struct drive *d, struct text path, const int64_t *since)
{
	int64_t time;

	return !since || !drive_modified(d, path, &time) || time > *since + MARGIN;
}

static int by_title(const void *a, const void *b)
{
	const struct cue_edit *x = a;
	const struct cue_edit *y = b;
	const size_t n = x->title.len < y->title.len ? x->title.len : y->title.len;
	int order = n ? memcmp(x->title.s, y->title.s, n) : 0;

	if (!order)
		order = (x->title.len > y->title.len) - (x->title.len < y->title.len);
	return order ? order : strcmp(x->path.s ? x->path.s : "", y->path.s ? y->path.s : "");
}

static bool has_sections(const struct buf *file)
{
	struct anlz_section s;
	size_t at = 0;

	return anlz_next(file->data, file->len, &at, &s);
}

// Looks at one track; false without memory.
static bool look(struct cue_edits *edits, const struct drive *d, size_t index, struct text exported, const int64_t *since)
{
	struct library *lib = &edits->contents.lib;
	const struct lib_track *t = &lib->tracks[index];
	struct cue_edit *e = &edits->list[edits->count];
	const struct text base = change_analysis_base(d, t->analyze_path);
	struct buf ext = { 0 };
	struct buf dat = { 0 };
	bool ok = true;

	if (!base.len)
		return true;

	const struct text ext_path = library_join(lib, base, analysis_extensions[ANALYSIS_EXT]);
	const struct text dat_path = library_join(lib, base, analysis_extensions[ANALYSIS_DAT]);
	if (lib->failed)
		return false;
	if (!changed_since(d, ext_path, since) && !changed_since(d, dat_path, since))
		return true;
	if (!drive_load(d, ext_path, &ext))
		ext.len = 0;
	if (!drive_load(d, dat_path, &dat))
		dat.len = 0;
	if (has_sections(&ext) || has_sections(&dat)) {
		*e = (struct cue_edit){ .path = t->file_path, .source = edits->contents.sources[index], .title = t->title, .artist = t->artist, .exported = exported };
		ok = analysis_read_cues(&e->cues, (struct analysis_bytes){ ext.data, ext.len }, (struct analysis_bytes){ dat.data, dat.len }) == ANLZ_OK && analysis_cues_code(e->now, &e->cues);
		if (ok && !text_equal(exported, (struct text){ e->now, strlen(e->now) }))
			edits->count++;
		else
			analysis_free_cues(&e->cues);
	}
	buf_free(&ext);
	buf_free(&dat);
	return ok;
}

bool edits_find(struct cue_edits *edits, const char *root)
{
	struct library *lib = &edits->contents.lib;
	struct records codes = { 0 };
	struct drive d;
	int64_t time;

	edits->list = NULL;
	edits->count = 0;
	if (!contents_read(&edits->contents, root))
		return false;
	if (!drive_open(&d, root)) {
		snprintf(edits->contents.error, sizeof(edits->contents.error), "%s", d.error);
		return false;
	}

	const bool known = drive_modified(&d, TEXT(RECORDS_CUES), &time);
	records_load(&codes, lib, &d, TEXT(RECORDS_CUES), RECORD_TEXTS);
	edits->list = calloc(lib->track_count + 1, sizeof(*edits->list));
	bool ok = edits->list && !lib->failed;
	for (size_t i = 0; ok && i < lib->track_count; i++) {
		const struct text *code = records_find(&codes, lib->tracks[i].file_path);

		if (code)
			ok = look(edits, &d, i, *code, known ? &time : NULL);
	}
	records_free(&codes);
	if (!ok)
		snprintf(edits->contents.error, sizeof(edits->contents.error), "out of memory");
	else if (edits->count)
		qsort(edits->list, edits->count, sizeof(*edits->list), by_title);
	return ok;
}

void edits_free(struct cue_edits *edits)
{
	for (size_t i = 0; i < edits->count; i++)
		analysis_free_cues(&edits->list[i].cues);
	free(edits->list);
	edits->list = NULL;
	edits->count = 0;
	contents_free(&edits->contents);
}

bool edits_taken(const char *root, const struct record *taken, size_t count)
{
	struct library lib = { 0 };
	struct records codes = { 0 };
	struct buf out = { 0 };
	struct drive d;
	bool ok = drive_open(&d, root);

	if (ok) {
		records_load(&codes, &lib, &d, TEXT(RECORDS_CUES), RECORD_TEXTS);
		for (size_t i = 0; i < count; i++)
			records_set(&codes, &lib, taken[i].key, taken[i].value);
		records_write(&out, &codes, RECORD_TEXTS);
		// It keeps its time: the other tracks have not been looked at since.
		ok = !lib.failed && drive_note(&d, TEXT(RECORDS_CUES), &out, true);
	}
	buf_free(&out);
	records_free(&codes);
	library_free(&lib);
	return ok;
}
