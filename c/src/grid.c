#define _DEFAULT_SOURCE
#include "grid.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "bytes.h"

#define FILE_HEADER 28
#define SECTION_HEADER 12

// A day at 400 BPM needs less than 5 MiB.
#define MAX_SECTION (8 << 20)

enum grid_ext grid_ext_kind(const struct anlz_section *s, const struct buf *made, size_t count)
{
	static const uint8_t zeros[24];

	if (s->len < GRID_EXT_HEADER || s->header_len != GRID_EXT_HEADER)
		return GRID_EXT_OTHER;
	if (s->len == GRID_EXT_HEADER && memcmp(s->data + 24, zeros, sizeof(zeros)) == 0)
		return GRID_EXT_BAR_ONLY;
	if (s->len != GRID_EXT_HEADER + 2 * count || made->failed || memcmp(s->data, made->data, GRID_EXT_BAR) != 0)
		return GRID_EXT_OTHER;
	for (size_t i = 0; i < count; i++) {
		if (get_be16(s->data + GRID_EXT_HEADER + 2 * i) > 999)
			return GRID_EXT_OTHER;
	}
	return GRID_EXT_FULL;
}

// The first section with a tag, in a file that is complete.
static bool find(struct analysis_bytes file, const char *tag, struct anlz_section *s)
{
	size_t at;

	if (!file.len || anlz_check(file.data, file.len, &at) != ANLZ_OK)
		return false;
	at = 0;
	while (anlz_next(file.data, file.len, &at, s)) {
		if (strcmp(s->tag, tag) == 0)
			return true;
	}
	return false;
}

// Adds what the .EXT file knows about the beats.
static enum anlz_status add_ext(struct grid *grid, const struct anlz_section *dat, const struct anlz_section *s)
{
	struct anlz_beat *beats = calloc(grid->count, sizeof(*beats));
	uint16_t *zeros = calloc(grid->count, sizeof(*zeros));
	struct buf made = { 0 };
	enum anlz_status status = beats && zeros ? ANLZ_OK : ANLZ_ERR_MEMORY;

	if (status == ANLZ_OK) {
		for (size_t i = 0; i < grid->count; i++)
			beats[i] = anlz_beat_at(dat, i);
		anlz_beats_ext_write(&made, beats, zeros, grid->count);
		status = made.failed ? ANLZ_ERR_MEMORY : ANLZ_OK;
	}
	if (status == ANLZ_OK) {
		const enum grid_ext kind = grid_ext_kind(s, &made, grid->count);
		const uint32_t bar = kind == GRID_EXT_OTHER ? 0 : get_be32(s->data + GRID_EXT_BAR);

		grid->bar_start = bar <= grid->count ? bar : 0;
		for (size_t i = 0; kind == GRID_EXT_FULL && i < grid->count; i++)
			grid->beats[i].us += get_be16(s->data + GRID_EXT_HEADER + 2 * i);
	}
	buf_free(&made);
	free(beats);
	free(zeros);
	return status;
}

// Whether the beats are ones a player can use, each after the one before. At the end several can have
// the same time: a grid that was moved is cut off there.
static bool good_beats(const struct grid *grid)
{
	const uint64_t end = grid->beats[grid->count - 1].us;

	for (size_t i = 0; i < grid->count; i++) {
		const struct analysis_beat *b = &grid->beats[i];

		if (b->beat < 1 || b->beat > 4 || !(b->bpm > 0))
			return false;
		if (i && (b->us < b[-1].us || (b->us == b[-1].us && b->us != end)))
			return false;
	}
	return true;
}

enum anlz_status grid_read(struct grid *grid, struct analysis_bytes ext, struct analysis_bytes dat)
{
	struct anlz_section s;
	struct anlz_section more;
	enum anlz_status status = ANLZ_OK;

	if (!find(dat, "PQTZ", &s) || anlz_beats_count(&s, &grid->count) != ANLZ_OK || !grid->count) {
		grid->count = 0;
		return ANLZ_ERR_BEATS;
	}
	grid->beats = calloc(grid->count, sizeof(*grid->beats));
	if (!grid->beats) {
		grid->count = 0;
		return ANLZ_ERR_MEMORY;
	}
	for (size_t i = 0; i < grid->count; i++) {
		const struct anlz_beat b = anlz_beat_at(&s, i);

		grid->beats[i] = (struct analysis_beat){ .us = (uint64_t)b.ms * 1000, .bpm = b.bpm100 / 100.0, .beat = b.beat <= 4 ? (uint8_t)b.beat : 0 };
	}
	if (find(ext, "PQT2", &more))
		status = add_ext(grid, &s, &more);
	return status == ANLZ_OK && !good_beats(grid) ? ANLZ_ERR_BEATS : status;
}

void grid_free(struct grid *grid)
{
	free(grid->beats);
	*grid = (struct grid){ 0 };
}

// ---------------------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------------------

static bool read_at(int fd, uint8_t *data, size_t len, off_t at)
{
	while (len) {
		const ssize_t n = pread(fd, data, len, at);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0)
			return false;
		data += n;
		at += n;
		len -= (size_t)n;
	}
	return true;
}

// Makes a file with only the first section that has this tag; false when there is none.
static bool pick(struct buf *out, int fd, const char tag[4])
{
	uint8_t h[SECTION_HEADER];
	struct stat st;

	if (fstat(fd, &st) != 0 || !S_ISREG(st.st_mode) || !read_at(fd, h, sizeof(h), 0))
		return false;
	if (memcmp(h, "PMAI", 4) != 0 || get_be32(h + 4) != FILE_HEADER || get_be32(h + 8) != (uint64_t)st.st_size)
		return false;

	for (off_t at = FILE_HEADER; st.st_size - at >= SECTION_HEADER;) {
		if (!read_at(fd, h, sizeof(h), at))
			return false;

		const uint32_t header_len = get_be32(h + 4);
		const uint32_t len = get_be32(h + 8);
		if (header_len < SECTION_HEADER || header_len > len || (off_t)len > st.st_size - at)
			return false;
		if (memcmp(h, tag, 4) == 0) {
			if (len > MAX_SECTION)
				return false;
			anlz_begin(out);
			const size_t from = out->len;
			buf_add_zeros(out, len);
			return !out->failed && read_at(fd, out->data + from, len, at) && anlz_finish(out) == ANLZ_OK;
		}
		at += len;
	}
	return false;
}

static void load(struct buf *out, const char *path, const char tag[4])
{
	const int fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC);

	if (fd < 0)
		return;
	if (!pick(out, fd, tag))
		out->len = 0;
	close(fd);
}

enum anlz_status grid_load(struct grid *grid, const char *dat_path)
{
	const char *name = strrchr(dat_path, '/');
	const char *dot = strrchr(name ? name : dat_path, '.');
	const size_t len = dot ? (size_t)(dot - dat_path) : strlen(dat_path);
	char *ext_path = malloc(len + sizeof(".EXT"));
	struct buf dat = { 0 };
	struct buf ext = { 0 };

	if (!ext_path)
		return ANLZ_ERR_MEMORY;
	memcpy(ext_path, dat_path, len);
	memcpy(ext_path + len, ".EXT", sizeof(".EXT"));
	load(&dat, dat_path, "PQTZ");
	load(&ext, ext_path, "PQT2");

	const enum anlz_status status = grid_read(grid, (struct analysis_bytes){ ext.data, ext.len }, (struct analysis_bytes){ dat.data, dat.len });
	buf_free(&dat);
	buf_free(&ext);
	free(ext_path);
	return status;
}
