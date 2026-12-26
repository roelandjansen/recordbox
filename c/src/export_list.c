#include "export_list.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "file.h"

// Files a track can have: three for its analysis, its embedding and two pictures.
#define TRACK_FILES 6
#define MAX_PARTS 1024

struct line {
	char *part[MAX_PARTS];
	size_t count;
};

static struct text text_of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

static bool number(const char *s, long long min, long long max, long long *out)
{
	char *end;

	errno = 0;
	*out = strtoll(s, &end, 10);
	return end != s && *end == '\0' && errno == 0 && *out >= min && *out <= max;
}

//
// Files of a track
//

static bool load(struct export_list *l, const char *path, struct analysis_bytes *out)
{
	struct buf *b = &l->files[l->file_count++];

	if (!file_read(path, b))
		return false;
	*out = (struct analysis_bytes){ b->data, b->len };
	return true;
}

// The beats of the analysis file, and its waveforms and phrases with it.
static bool load_analysis(struct export_list *l, struct export_track *t, const char *base)
{
	static const char *const ext[ANALYSIS_FILES] = { "DAT", "EXT", "2EX" };
	struct anlz_section s;
	size_t at = 0;

	for (size_t i = 0; i < ANALYSIS_FILES; i++) {
		char path[4096];

		if (snprintf(path, sizeof(path), "%s.%s", base, ext[i]) >= (int)sizeof(path) || !load(l, path, &t->analysis.rekordbox[i]))
			return false;
	}
	t->analysis.grid_same = true;

	const struct analysis_bytes dat = t->analysis.rekordbox[ANALYSIS_DAT];
	while (anlz_next(dat.data, dat.len, &at, &s)) {
		size_t count;

		if (strcmp(s.tag, "PQTZ") != 0 || anlz_beats_count(&s, &count) != ANLZ_OK || count == 0)
			continue;

		struct buf beats = { 0 };
		for (size_t i = 0; i < count; i++) {
			const struct anlz_beat b = anlz_beat_at(&s, i);
			const struct analysis_beat beat = { (uint64_t)b.ms * 1000, b.bpm100 / 100.0, (uint8_t)b.beat };

			buf_add(&beats, &beat, sizeof(beat));
		}
		// A library's memory is good for any type.
		t->analysis.beats = (const struct analysis_beat *)(const void *)library_text(&l->texts, beats.data, beats.len).s;
		t->analysis.beat_count = t->analysis.beats ? count : 0;
		buf_free(&beats);
	}
	return true;
}

//
// Lines
//

struct text_field {
	const char *name;
	size_t offset;
};

#define FIELD(name, member) { name, offsetof(struct lib_track, member) }

static const struct text_field text_fields[] = {
	FIELD("title", title), FIELD("artist", artist), FIELD("album", album), FIELD("album-artist", album_artist), FIELD("genre", genre),
	FIELD("label", label), FIELD("remixer", remixer), FIELD("original-artist", original_artist), FIELD("composer", composer), FIELD("key", key),
	FIELD("mix-name", mix_name), FIELD("comment", comment), FIELD("message", message), FIELD("lyricist", lyricist),
	FIELD("date-added", date_added), FIELD("release-date", release_date),
};

static bool track_text(struct export_track *t, const struct line *line)
{
	for (size_t i = 0; i < sizeof(text_fields) / sizeof(*text_fields); i++) {
		if (strcmp(line->part[0], text_fields[i].name) == 0) {
			const struct text value = text_of(line->part[1]);

			memcpy((char *)&t->info + text_fields[i].offset, &value, sizeof(value));
			return true;
		}
	}
	return false;
}

static bool track_number(struct export_track *t, const struct line *line)
{
	const char *name = line->part[0];
	struct lib_track *i = &t->info;
	long long n;

	if (!number(line->part[1], 0, UINT32_MAX, &n))
		return false;
	if (strcmp(name, "samples") == 0)
		t->analysis.samples = (uint64_t)n;
	else if (strcmp(name, "bpm100") == 0)
		i->bpm100 = (uint32_t)n;
	else if (strcmp(name, "bitrate") == 0)
		i->bitrate = (uint32_t)n;
	else if (strcmp(name, "sample-rate") == 0)
		i->sample_rate = (uint32_t)n;
	else if (strcmp(name, "track-no") == 0)
		i->track_no = (uint32_t)n;
	else if (n > UINT16_MAX)
		return false;
	else if (strcmp(name, "disc-no") == 0)
		i->disc_no = (uint16_t)n;
	else if (strcmp(name, "year") == 0)
		i->year = (uint16_t)n;
	else if (strcmp(name, "duration") == 0)
		i->duration = (uint16_t)n;
	else if (strcmp(name, "sample-depth") == 0)
		i->sample_depth = (uint16_t)n;
	else if (strcmp(name, "rating") == 0)
		i->rating = (uint8_t)(n > 5 ? 5 : n);
	else if (strcmp(name, "color") == 0)
		i->color = (uint8_t)(n > TRACK_COLORS ? TRACK_COLORS : n);
	else if (strcmp(name, "autoload") == 0)
		i->autoload = n != 0;
	else
		return false;
	return true;
}

// Lists that grow line by line. The lists before stay in memory until the end.
static void *longer(struct export_list *l, const void *list, size_t count, size_t size)
{
	struct buf b = { 0 };

	buf_add(&b, list, count * size);
	buf_add_zeros(&b, size);

	void *p = (void *)(uintptr_t)library_text(&l->texts, b.data, b.len).s;
	buf_free(&b);
	return p;
}

// cue <A-H or memory> <start ms> <end ms, 0: no loop> <color> <comment>
static bool track_cue(struct export_list *l, struct export_track *t, const struct line *line)
{
	struct analysis_cue c = { .slot = CUE_MEMORY };
	const char *slot = line->part[1];
	long long start;
	long long end;
	long long color;

	if (line->count != 6 || !number(line->part[2], 0, UINT32_MAX, &start) || !number(line->part[3], 0, UINT32_MAX, &end) || !number(line->part[4], 0, 255, &color))
		return false;
	if (slot[0] >= 'A' && slot[0] < 'A' + HOT_CUES && slot[1] == '\0')
		c.slot = slot[0] - 'A';
	else if (strcmp(slot, "memory") != 0)
		return false;
	c.start_us = (uint64_t)start * 1000;
	c.end_us = (uint64_t)end * 1000;
	c.color = (uint8_t)color;
	c.comment = text_of(line->part[5]);

	struct analysis_cue *cues = longer(l, t->analysis.cues, t->analysis.cue_count, sizeof(c));
	if (cues) {
		cues[t->analysis.cue_count++] = c;
		t->analysis.cues = cues;
	}
	return true;
}

static bool track_tag(struct export_list *l, struct export_track *t, const struct line *line)
{
	struct export_tag *tags = longer(l, t->tags, t->tag_count, sizeof(*tags));

	if (line->count != 3)
		return false;
	if (tags) {
		tags[t->tag_count++] = (struct export_tag){ text_of(line->part[1]), text_of(line->part[2]) };
		t->tags = tags;
	}
	return true;
}

// Lines that belong to the track before them.
static bool track_line(struct export_list *l, struct export_track *t, const struct line *line)
{
	const char *name = line->part[0];

	if (strcmp(name, "cue") == 0)
		return track_cue(l, t, line);
	if (strcmp(name, "tag") == 0)
		return track_tag(l, t, line);
	if (strcmp(name, "picture") == 0) {
		if (line->count != 4)
			return false;
		t->picture.key = text_of(line->part[1]);
		return !t->picture.small.data && load(l, line->part[2], &t->picture.small) && load(l, line->part[3], &t->picture.large);
	}
	if (line->count != 2)
		return false;
	if (strcmp(name, "analysis") == 0)
		return !t->analysis.grid_same && load_analysis(l, t, line->part[1]);
	if (strcmp(name, "embedding") == 0)
		return !t->embedding.data && load(l, line->part[1], &t->embedding);
	return track_text(t, line) || track_number(t, line);
}

static bool node_line(struct export_list *l, const struct line *line)
{
	struct export_node *n = &l->nodes[l->request.node_count];
	long long id;
	long long parent;

	if (line->count < 4 || !number(line->part[1], 1, INT64_MAX, &id) || !number(line->part[2], 0, INT64_MAX, &parent))
		return false;
	n->id = id;
	n->folder = strcmp(line->part[0], "folder") == 0;
	n->name = text_of(line->part[3]);
	for (size_t i = 0; parent && i < l->request.node_count; i++) {
		if (l->nodes[i].id == parent)
			n->parent = i + 1;
	}
	if ((parent && !n->parent) || (n->folder && line->count > 4))
		return false;

	int64_t *tracks = NULL;
	if (line->count > 4) {
		int64_t ids[MAX_PARTS];

		for (size_t i = 4; i < line->count; i++) {
			long long track;

			if (!number(line->part[i], INT64_MIN, INT64_MAX, &track))
				return false;
			ids[i - 4] = track;
		}
		n->track_count = line->count - 4;
		tracks = (int64_t *)(uintptr_t)library_text(&l->texts, ids, n->track_count * sizeof(*ids)).s;
	}
	n->tracks = tracks;
	l->request.node_count++;
	return true;
}

static bool category_line(struct export_list *l, const struct line *line)
{
	struct export_category *c = &l->categories[l->request.category_count++];
	struct text tags[MAX_PARTS];

	c->name = text_of(line->part[1]);
	c->tag_count = line->count - 2;
	for (size_t i = 0; i < c->tag_count; i++)
		tags[i] = text_of(line->part[i + 2]);
	c->tags = (const struct text *)(const void *)library_text(&l->texts, tags, c->tag_count * sizeof(*tags)).s;
	return true;
}

static bool option(struct export_request *r, const char *name)
{
	if (strcmp(name, "fat32") == 0)
		r->fat32 = true;
	else if (strcmp(name, "copy-changed") == 0)
		r->copy_changed = true;
	else if (strcmp(name, "keep-cues") == 0)
		r->keep_cues = true;
	else if (strcmp(name, "remove-unused") == 0)
		r->remove_unused = true;
	else
		return false;
	return true;
}

static bool read_line(struct export_list *l, const struct line *line)
{
	const char *name = line->part[0];
	struct export_request *r = &l->request;
	long long n;

	if (line->count == 1)
		return option(r, name);
	if (strcmp(name, "track") == 0) {
		struct export_track *t = &l->tracks[r->track_count];

		if (line->count != 3 || !number(line->part[1], INT64_MIN, INT64_MAX, &n))
			return false;
		r->track_count++;
		t->id = n;
		t->file = line->part[2];
		return true;
	}
	if (strcmp(name, "playlist") == 0 || strcmp(name, "folder") == 0)
		return node_line(l, line);
	if (strcmp(name, "category") == 0)
		return category_line(l, line);
	if (strcmp(name, "remove-list") == 0) {
		if (line->count != 2 || !number(line->part[1], 1, UINT32_MAX, &n))
			return false;
		l->remove[r->remove_node_count++] = (uint32_t)n;
		return true;
	}
	if (strcmp(name, "device-name") == 0) {
		l->device_name = text_of(line->part[1]);
		r->device_name = &l->device_name;
		return line->count == 2;
	}
	return r->track_count && track_line(l, &l->tracks[r->track_count - 1], line);
}

// Splits a line at its tabs, in place.
static bool split(struct line *line, char *s)
{
	line->count = 0;
	while (s && line->count < MAX_PARTS) {
		char *tab = strchr(s, '\t');

		line->part[line->count++] = s;
		if (tab)
			*tab++ = '\0';
		s = tab;
	}
	return !s;
}

bool export_list_read(struct export_list *list, const char *path)
{
	size_t lines = 1;
	size_t number = 0;
	struct line line;

	*list = (struct export_list){ 0 };
	settings_init(&list->request.settings);
	if (!file_read(path, &list->file))
		return false;
	for (size_t i = 0; i < list->file.len; i++)
		lines += list->file.data[i] == '\n';
	buf_add_u8(&list->file, '\0');
	list->tracks = calloc(lines, sizeof(*list->tracks));
	list->nodes = calloc(lines, sizeof(*list->nodes));
	list->categories = calloc(lines, sizeof(*list->categories));
	list->remove = calloc(lines, sizeof(*list->remove));
	// Each line reads at most three files, and each kind of file is read once for a track.
	list->files = calloc(lines * TRACK_FILES, sizeof(*list->files));

	bool ok = list->tracks && list->nodes && list->categories && list->remove && list->files && !list->file.failed;
	if (!ok)
		fprintf(stderr, "out of memory\n");
	for (char *s = (char *)list->file.data; ok && s;) {
		char *next = strchr(s, '\n');

		if (next)
			*next++ = '\0';
		number++;
		if (*s && *s != '#' && !(split(&line, s) && read_line(list, &line))) {
			fprintf(stderr, "%s: line %zu (%s) is not right\n", path, number, line.part[0]);
			ok = false;
		}
		s = next;
	}
	if (ok && list->texts.failed) {
		fprintf(stderr, "out of memory\n");
		ok = false;
	}
	list->request.tracks = list->tracks;
	list->request.nodes = list->nodes;
	list->request.categories = list->categories;
	list->request.remove_nodes = list->remove;
	return ok;
}

void export_list_free(struct export_list *list)
{
	for (size_t i = 0; i < list->file_count; i++)
		buf_free(&list->files[i]);
	free(list->files);
	free(list->tracks);
	free(list->nodes);
	free(list->categories);
	free(list->remove);
	buf_free(&list->file);
	library_free(&list->texts);
	*list = (struct export_list){ 0 };
}
