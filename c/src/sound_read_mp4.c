#define _GNU_SOURCE

#include "sound_read_mp4.h"

#include <stdlib.h>
#include <string.h>

#include "bytes.h"
#include "sound_read_file.h"

// What describes a file is not longer than this.
#define MOOV_MAX (256u << 20)
#define PACKET_MAX (1u << 24)

struct mp4_part mp4_part(struct mp4_part in, const char *name)
{
	while (in.len >= 8) {
		uint64_t len = get_be32(in.at);
		size_t head = 8;

		if (len == 1 && in.len >= 16) {
			len = (uint64_t)get_be32(in.at + 8) << 32 | get_be32(in.at + 12);
			head = 16;
		} else if (len == 0) {
			len = in.len;
		}
		if (len < head || len > in.len)
			break;
		if (memcmp(in.at + 4, name, 4) == 0)
			return (struct mp4_part){ in.at + head, (size_t)len - head };
		in.at += len;
		in.len -= (size_t)len;
	}
	return (struct mp4_part){ 0 };
}

static struct mp4_part behind(struct mp4_part p, size_t n)
{
	return n <= p.len ? (struct mp4_part){ p.at + n, p.len - n } : (struct mp4_part){ 0 };
}

static uint8_t *load_moov(int fd, uint64_t size, struct mp4_part *moov)
{
	uint64_t at = 0;
	uint8_t s[16];

	while (sound_read_at(fd, at, s, 16) == 16) {
		uint64_t len = get_be32(s);
		size_t head = 8;
		uint8_t *data;

		if (len == 1) {
			len = (uint64_t)get_be32(s + 8) << 32 | get_be32(s + 12);
			head = 16;
		} else if (len == 0) {
			len = size - at;
		}
		if (len < head || len > size - at)
			break;
		if (memcmp(s + 4, "moov", 4) == 0) {
			if (len > MOOV_MAX)
				break;
			data = malloc((size_t)len);
			if (!data)
				break;
			*moov = (struct mp4_part){ data, sound_read_at(fd, at + head, data, (size_t)len - head) };
			return data;
		}
		at += len;
	}

	return NULL;
}

struct mp4_part mp4_setting(const struct mp4 *m, const char *name)
{
	const unsigned version = m->entry.len >= 28 ? get_be16(m->entry.at + 8) : 9;
	const struct mp4_part inside = version > 2 ? (struct mp4_part){ 0 } : behind(m->entry, version == 0 ? 28 : version == 1 ? 44 : 64);
	const struct mp4_part s = mp4_part(inside, name);

	return s.at ? s : mp4_part(mp4_part(inside, "wave"), name);
}

// A table behind `head` bytes, with its number of entries right before it. Not more than there are.
static const uint8_t *table(struct mp4_part p, size_t head, size_t width, uint32_t *count)
{
	if (p.len < head)
		return NULL;
	*count = get_be32(p.at + head - 4);
	if (*count > (p.len - head) / width)
		*count = (uint32_t)((p.len - head) / width);
	return p.at + head;
}

static bool read_places(struct mp4 *m, struct mp4_part stbl, uint64_t file)
{
	const struct mp4_part sizes = mp4_part(stbl, "stsz");
	struct mp4_part chunks = mp4_part(stbl, "stco");

	if (!chunks.at) {
		chunks = mp4_part(stbl, "co64");
		m->wide = true;
	}
	m->runs = table(mp4_part(stbl, "stsc"), 8, 12, &m->run_count);
	m->chunks = table(chunks, 8, m->wide ? 8 : 4, &m->chunk_count);
	if (sizes.len < 12 || !m->runs || !m->chunks || !m->run_count)
		return false;
	m->size = get_be32(sizes.at + 4);
	m->sizes = table(sizes, 12, 4, &m->size_count);
	if (m->size)
		m->size_count = get_be32(sizes.at + 8);
	// (Not more blocks than the file has room for)
	if (m->size && m->size_count > file / m->size)
		m->size_count = (uint32_t)(file / m->size);
	return m->sizes != NULL;
}

bool mp4_find(struct mp4 *m, int fd, uint64_t size)
{
	struct mp4_part moov = { 0 };

	m->moov = load_moov(fd, size, &moov);
	while (m->moov && moov.len) {
		const struct mp4_part trak = mp4_part(moov, "trak");
		const struct mp4_part mdia = mp4_part(trak, "mdia");
		const struct mp4_part hdlr = mp4_part(mdia, "hdlr");
		const struct mp4_part mdhd = mp4_part(mdia, "mdhd");
		const struct mp4_part stbl = mp4_part(mp4_part(mdia, "minf"), "stbl");
		const struct mp4_part entries = behind(mp4_part(stbl, "stsd"), 8);
		char name[5] = { 0 };

		if (!trak.at)
			break;
		moov = behind(moov, (size_t)(trak.at + trak.len - moov.at));
		if (hdlr.len < 12 || memcmp(hdlr.at + 8, "soun", 4) != 0)
			continue;
		if (entries.len < 8)
			return false;
		memcpy(name, entries.at + 4, 4);
		m->entry = mp4_part(entries, name);
		m->timed = mdhd.len >= 24 && (mdhd.at[0] != 1 || mdhd.len >= 32);
		if (m->timed) {
			m->scale = get_be32(mdhd.at + (mdhd.at[0] == 1 ? 20 : 12));
			m->length = mdhd.at[0] == 1 ? (uint64_t)get_be32(mdhd.at + 24) << 32 | get_be32(mdhd.at + 28) : get_be32(mdhd.at + 16);
		}
		// (Files that come in pieces have no blocks here.)
		return m->entry.at && read_places(m, stbl, size) && m->size_count;
	}
	return false;
}

bool mp4_is(const struct mp4 *m, const char *name)
{
	return m->entry.at && memcmp(m->entry.at - 4, name, 4) == 0;
}

uint64_t mp4_frames(const struct mp4 *m, uint32_t rate)
{
	if (!m->scale || m->length >= UINT32_MAX)
		return 0;
	return m->scale == rate ? m->length : m->length * rate / m->scale;
}

// Where the next block is. False when there are no more.
static bool next_place(struct mp4 *m, uint64_t *at, uint32_t *len)
{
	if (m->index >= m->size_count)
		return false;
	// (A chunk can have no blocks in a file with errors.)
	while (m->in_chunk == 0) {
		const uint8_t *const place = m->chunks + (size_t)m->chunk * (m->wide ? 8 : 4);

		if (m->chunk >= m->chunk_count)
			return false;
		while (m->run + 1 < m->run_count && get_be32(m->runs + (size_t)(m->run + 1) * 12) <= m->chunk + 1)
			m->run++;
		m->in_chunk = get_be32(m->runs + (size_t)m->run * 12 + 4);
		m->at = m->wide ? (uint64_t)get_be32(place) << 32 | get_be32(place + 4) : get_be32(place);
		m->chunk++;
	}
	*at = m->at;
	*len = m->size ? m->size : get_be32(m->sizes + (size_t)m->index * 4);
	m->at += *len;
	m->index++;
	m->in_chunk--;
	return true;
}

bool mp4_next(struct mp4 *m, int fd, const uint8_t **data, size_t *len)
{
	uint32_t n;
	uint64_t at;

	*data = NULL;
	*len = 0;
	if (!next_place(m, &at, &n))
		return false;
	if (n > PACKET_MAX)
		return true;
	if (n > m->room || !m->packet) {
		free(m->packet);
		m->room = (size_t)n + 1;
		m->packet = malloc(m->room);
		if (!m->packet) {
			m->room = 0;
			return true;
		}
	}
	if (sound_read_at(fd, at, m->packet, n) != n) {
		// The file ends here.
		m->index = m->size_count;
		return false;
	}
	*data = m->packet;
	*len = n;
	return true;
}

void mp4_free(struct mp4 *m)
{
	free(m->moov);
	free(m->packet);
}
