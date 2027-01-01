#define _DEFAULT_SOURCE
#define _FILE_OFFSET_BITS 64

#include "zip.h"

#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#include "files.h"
#include "unpack.h"

#define PART 1048576				// bytes that are read at once
#define MAX_UNPACKED 0x80000000		// of a compressed file, which is unpacked in memory

#define FILE_HEAD 0x04034b50
#define LIST_HEAD 0x02014b50
#define END 0x06054b50
#define END64 0x06064b50
#define FIND_END64 0x07064b50

#define FILE_HEAD_SIZE 30
#define LIST_HEAD_SIZE 46
#define END_SIZE 22
#define END64_SIZE 56
#define FIND_END64_SIZE 20

#define FIELD64 1					// the number of the field with 64-bit numbers
#define FIELD_NAME 0x7075			// of the one with the name in UTF-8
#define UTF8_NAME 0x0800
#define ENCRYPTED 0x0001
#define UNIX 3						// made by: then there is a file mode
#define VERSION64 45				// of the format, that is needed to read it

void zip_sum_start(struct zip_sum *s)
{
	for (uint32_t i = 0; i < 256; i++) {
		uint32_t n = i;

		for (int bit = 0; bit < 8; bit++)
			n = n >> 1 ^ (n & 1 ? 0xedb88320 : 0);
		s->table[0][i] = n;
	}
	for (size_t t = 1; t < 8; t++) {
		for (size_t i = 0; i < 256; i++)
			s->table[t][i] = s->table[t - 1][i] >> 8 ^ s->table[0][s->table[t - 1][i] & 0xff];
	}
}

uint32_t zip_sum_add(const struct zip_sum *s, uint32_t sum, const uint8_t *data, size_t len)
{
	const uint32_t (*t)[256] = s->table;
	uint32_t n = ~sum;

	for (; len >= 8; len -= 8, data += 8) {
		n ^= (uint32_t)data[0] | (uint32_t)data[1] << 8 | (uint32_t)data[2] << 16 | (uint32_t)data[3] << 24;
		n = t[7][n & 0xff] ^ t[6][n >> 8 & 0xff] ^ t[5][n >> 16 & 0xff] ^ t[4][n >> 24] ^ t[3][data[4]] ^ t[2][data[5]] ^ t[1][data[6]] ^ t[0][data[7]];
	}
	while (len--)
		n = n >> 8 ^ t[0][(n ^ *data++) & 0xff];
	return ~n;
}

//
// Making one
//

static void add_number(struct buf *b, uint64_t n, int bytes)
{
	while (bytes-- > 0) {
		buf_add_u8(b, (uint8_t)n);
		n >>= 8;
	}
}

static bool put(struct zip_writer *z, const void *data, size_t len)
{
	if (!files_write(z->fd, data, len))
		return false;
	z->at += len;
	return true;
}

static bool no_memory(void)
{
	errno = ENOMEM;
	return false;
}

// Date and time of now, in steps of 2 s.
static uint32_t time_now(void)
{
	const time_t now = time(NULL);
	struct tm t;

	if (!localtime_r(&now, &t) || t.tm_year < 80 || t.tm_year > 207)
		return 1 << 21 | 1 << 16;
	return (uint32_t)(t.tm_year - 80) << 25 | (uint32_t)(t.tm_mon + 1) << 21 | (uint32_t)t.tm_mday << 16
		| (uint32_t)t.tm_hour << 11 | (uint32_t)t.tm_min << 5 | (uint32_t)t.tm_sec / 2;
}

static uint16_t flags_of(struct text name)
{
	for (size_t i = 0; i < name.len; i++) {
		if ((uint8_t)name.s[i] >= 0x80)
			return UTF8_NAME;
	}
	return 0;
}

bool zip_create(struct zip_writer *z, const char *path)
{
	*z = (struct zip_writer){ .limit = UINT32_MAX };
	zip_sum_start(&z->sum);
	z->time = time_now();
	z->fd = open(path, O_RDWR | O_CREAT | O_TRUNC | O_CLOEXEC, 0666);
	return z->fd >= 0;
}

// The head of the open file, always with 64-bit sizes: they are not known yet when it is first written.
static bool write_head(struct zip_writer *z, struct buf *b)
{
	const struct text name = { (const char *)z->name.data, z->name.len };

	add_number(b, FILE_HEAD, 4);
	add_number(b, VERSION64, 2);
	add_number(b, flags_of(name), 2);
	add_number(b, 0, 2);
	add_number(b, z->time, 4);
	add_number(b, z->crc, 4);
	add_number(b, UINT32_MAX, 4);
	add_number(b, UINT32_MAX, 4);
	add_number(b, name.len, 2);
	add_number(b, 20, 2);
	buf_add(b, name.s, name.len);
	add_number(b, FIELD64, 2);
	add_number(b, 16, 2);
	add_number(b, z->size, 8);
	add_number(b, z->size, 8);
	return !b->failed || no_memory();
}

bool zip_begin(struct zip_writer *z, struct text name)
{
	struct buf head = { 0 };
	bool done;

	if (z->open || name.len == 0 || name.len > UINT16_MAX) {
		errno = EINVAL;
		return false;
	}
	z->name.len = 0;
	buf_add(&z->name, name.s, name.len);
	z->from = z->at;
	z->size = 0;
	z->crc = 0;
	z->open = true;
	done = (!z->name.failed || no_memory()) && write_head(z, &head) && put(z, head.data, head.len);
	buf_free(&head);
	return done;
}

bool zip_add(struct zip_writer *z, const void *data, size_t len)
{
	if (!put(z, data, len))
		return false;
	z->size += len;
	z->crc = zip_sum_add(&z->sum, z->crc, data, len);
	return true;
}

// Writes at a place that was written before.
static bool put_at(struct zip_writer *z, const struct buf *b, uint64_t at)
{
	return lseek(z->fd, (off_t)at, SEEK_SET) >= 0 && files_write(z->fd, b->data, b->len) && lseek(z->fd, (off_t)z->at, SEEK_SET) >= 0;
}

static void list_file(struct zip_writer *z)
{
	struct buf *b = &z->directory;
	const struct text name = { (const char *)z->name.data, z->name.len };
	const bool large = z->size >= z->limit;
	const bool far = z->from >= z->limit;
	const unsigned field = (large ? 16u : 0u) + (far ? 8u : 0u);

	add_number(b, LIST_HEAD, 4);
	// Made by: Unix.
	add_number(b, 3 << 8 | VERSION64, 2);
	add_number(b, VERSION64, 2);
	add_number(b, flags_of(name), 2);
	add_number(b, 0, 2);
	add_number(b, z->time, 4);
	add_number(b, z->crc, 4);
	add_number(b, large ? UINT32_MAX : z->size, 4);
	add_number(b, large ? UINT32_MAX : z->size, 4);
	add_number(b, name.len, 2);
	add_number(b, field ? field + 4 : 0, 2);
	add_number(b, 0, 2);
	add_number(b, 0, 2);
	add_number(b, 0, 2);
	// A plain file that its owner can write, and everybody can read.
	add_number(b, (uint32_t)0100644 << 16, 4);
	add_number(b, far ? UINT32_MAX : z->from, 4);
	buf_add(b, name.s, name.len);
	if (field) {
		add_number(b, FIELD64, 2);
		add_number(b, field, 2);
		if (large) {
			add_number(b, z->size, 8);
			add_number(b, z->size, 8);
		}
		if (far)
			add_number(b, z->from, 8);
	}
}

bool zip_end(struct zip_writer *z)
{
	struct buf head = { 0 };
	const bool done = write_head(z, &head) && put_at(z, &head, z->from);

	buf_free(&head);
	if (!done)
		return false;
	list_file(z);
	z->count++;
	z->open = false;
	return !z->directory.failed || no_memory();
}

bool zip_undo(struct zip_writer *z)
{
	if (ftruncate(z->fd, (off_t)z->from) != 0 || lseek(z->fd, (off_t)z->from, SEEK_SET) < 0)
		return false;
	z->at = z->from;
	z->open = false;
	return true;
}

bool zip_finish(struct zip_writer *z)
{
	const uint64_t from = z->at;
	const uint64_t size = z->directory.len;
	const uint64_t end = from + size;
	const bool many = z->count >= (z->limit < UINT16_MAX ? z->limit : UINT16_MAX);
	const bool large = many || size >= z->limit || from >= z->limit;
	struct buf b = { 0 };
	bool done;

	if (large) {
		add_number(&b, END64, 4);
		add_number(&b, END64_SIZE - 12, 8);
		add_number(&b, 3 << 8 | VERSION64, 2);
		add_number(&b, VERSION64, 2);
		add_number(&b, 0, 8);
		add_number(&b, z->count, 8);
		add_number(&b, z->count, 8);
		add_number(&b, size, 8);
		add_number(&b, from, 8);
		add_number(&b, FIND_END64, 4);
		add_number(&b, 0, 4);
		add_number(&b, end, 8);
		add_number(&b, 1, 4);
	}
	add_number(&b, END, 4);
	add_number(&b, 0, 4);
	add_number(&b, large ? UINT16_MAX : z->count, 2);
	add_number(&b, large ? UINT16_MAX : z->count, 2);
	add_number(&b, large ? UINT32_MAX : size, 4);
	add_number(&b, large ? UINT32_MAX : from, 4);
	add_number(&b, 0, 2);
	done = (!b.failed || no_memory()) && put(z, z->directory.data, z->directory.len) && put(z, b.data, b.len) && fsync(z->fd) == 0;
	buf_free(&b);
	if (done) {
		done = close(z->fd) == 0;
		z->fd = -1;
	}
	return done;
}

void zip_close_writer(struct zip_writer *z)
{
	const int why = errno;

	if (z->fd >= 0)
		close(z->fd);
	z->fd = -1;
	buf_free(&z->name);
	buf_free(&z->directory);
	errno = why;
}

//
// Reading one
//

static uint64_t number(const uint8_t *p, int bytes)
{
	uint64_t n = 0;

	while (bytes-- > 0)
		n = n << 8 | p[bytes];
	return n;
}

static bool read_at(const struct zip *z, uint64_t at, uint8_t *out, size_t len)
{
	if (at > z->len || len > z->len - at) {
		errno = EINVAL;
		return false;
	}
	while (len) {
		const ssize_t n = pread(z->fd, out, len, (off_t)at);

		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0) {
			// It became shorter.
			if (n == 0)
				errno = EIO;
			return false;
		}
		out += n;
		at += (uint64_t)n;
		len -= (size_t)n;
	}
	return true;
}

// Where the last part of the file begins: behind it there can be a comment.
static bool find_end(const struct zip *z, uint64_t *at)
{
	const size_t len = z->len < END_SIZE + UINT16_MAX ? (size_t)z->len : END_SIZE + UINT16_MAX;
	uint8_t *last = len >= END_SIZE ? malloc(len) : NULL;
	bool found = false;

	if (last && read_at(z, z->len - len, last, len)) {
		for (size_t i = len - END_SIZE + 1; !found && i-- > 0;) {
			found = number(last + i, 4) == END && number(last + i + 20, 2) <= len - END_SIZE - i;
			if (found)
				*at = z->len - len + i;
		}
	}
	free(last);
	return found;
}

// Reads the list of files. `shift` gets how much there is before the zip file, as in a program that unpacks itself.
static bool read_directory(struct zip *z, uint64_t *count, uint64_t *shift)
{
	uint8_t end[END64_SIZE];
	uint64_t at;
	uint64_t size;
	uint64_t from;

	if (!find_end(z, &at) || !read_at(z, at, end, END_SIZE))
		return false;
	*count = number(end + 10, 2);
	size = number(end + 12, 4);
	from = number(end + 16, 4);
	if (at >= FIND_END64_SIZE && (*count == UINT16_MAX || size == UINT32_MAX || from == UINT32_MAX)
			&& read_at(z, at - FIND_END64_SIZE, end, FIND_END64_SIZE) && number(end, 4) == FIND_END64) {
		if (at < FIND_END64_SIZE + END64_SIZE || !read_at(z, at - FIND_END64_SIZE - END64_SIZE, end, END64_SIZE) || number(end, 4) != END64)
			return false;
		at -= FIND_END64_SIZE + END64_SIZE;
		*count = number(end + 32, 8);
		size = number(end + 40, 8);
		from = number(end + 48, 8);
	}
	if (size > at || from > at - size || !buf_reserve(&z->directory, size ? (size_t)size : 1) || !read_at(z, at - size, z->directory.data, (size_t)size))
		return false;
	z->directory.len = (size_t)size;
	*shift = at - size - from;
	return true;
}

// The numbers that did not fit in 32 bits. There can be more than one of these fields: the backups of older versions
// have one that is not filled in, and then the right one.
static bool read_field64(const uint8_t *p, size_t len, struct zip_entry *e)
{
	uint64_t *const numbers[] = { &e->size, &e->packed, &e->at };
	const bool wanted[] = { e->size == UINT32_MAX, e->packed == UINT32_MAX, e->at == UINT32_MAX };

	while (len >= 4) {
		const size_t size = (size_t)number(p + 2, 2);
		size_t at = 0;

		if (size > len - 4)
			return false;
		for (size_t i = 0; number(p, 2) == FIELD64 && i < 3; i++) {
			if (!wanted[i])
				continue;
			if (at + 8 > size)
				return false;
			*numbers[i] = number(p + 4 + at, 8);
			at += 8;
		}
		p += 4 + size;
		len -= 4 + size;
	}
	return true;
}

// Programs that write a name in the letters of their own system can have it in UTF-8 in a field beside it. It counts
// when it was made for the name that is there.
static void read_name_field(const struct zip *z, const uint8_t *p, size_t len, struct zip_entry *e)
{
	while (len >= 4) {
		const size_t size = (size_t)number(p + 2, 2);

		if (size > len - 4)
			return;
		if (number(p, 2) == FIELD_NAME && size > 5 && p[4] == 1 && number(p + 5, 4) == zip_sum_add(&z->sum, 0, (const uint8_t *)e->name.s, e->name.len)) {
			e->name = (struct text){ (const char *)p + 9, size - 5 };
			e->utf8 = true;
			return;
		}
		p += 4 + size;
		len -= 4 + size;
	}
}

static bool read_list(struct zip *z, uint64_t count, uint64_t shift)
{
	const uint8_t *p = z->directory.data;
	size_t left = z->directory.len;

	for (uint64_t i = 0; i < count; i++) {
		struct zip_entry e = { 0 };
		size_t name;
		size_t field;
		size_t all;

		if (left < LIST_HEAD_SIZE || number(p, 4) != LIST_HEAD)
			return false;
		e.encrypted = number(p + 8, 2) & ENCRYPTED;
		e.utf8 = number(p + 8, 2) & UTF8_NAME;
		e.link = p[5] == UNIX && (number(p + 40, 2) & 0xf000) == 0xa000;
		e.method = (uint16_t)number(p + 10, 2);
		e.crc = (uint32_t)number(p + 16, 4);
		e.packed = number(p + 20, 4);
		e.size = number(p + 24, 4);
		name = (size_t)number(p + 28, 2);
		field = (size_t)number(p + 30, 2);
		all = LIST_HEAD_SIZE + name + field + (size_t)number(p + 32, 2);
		e.at = number(p + 42, 4);
		e.name = (struct text){ (const char *)p + LIST_HEAD_SIZE, name };
		if (all > left || !read_field64(p + LIST_HEAD_SIZE + name, field, &e) || e.at > z->len - shift)
			return false;
		read_name_field(z, p + LIST_HEAD_SIZE + name, field, &e);
		e.at += shift;
		buf_add(&z->list, &e, sizeof(e));
		p += all;
		left -= all;
	}
	return !z->list.failed;
}

bool zip_open(struct zip *z, const char *path)
{
	uint64_t count;
	uint64_t shift;
	struct stat s;

	*z = (struct zip){ .fd = open(path, O_RDONLY | O_CLOEXEC) };
	if (z->fd < 0 || fstat(z->fd, &s) != 0 || !S_ISREG(s.st_mode))
		return false;
	z->len = (uint64_t)s.st_size;
	zip_sum_start(&z->sum);
	if (!read_directory(z, &count, &shift) || !read_list(z, count, shift))
		return false;
	z->entries = (const struct zip_entry *)(const void *)z->list.data;
	z->count = (size_t)count;
	return true;
}

void zip_close(struct zip *z)
{
	if (z->fd >= 0)
		close(z->fd);
	buf_free(&z->directory);
	buf_free(&z->list);
	*z = (struct zip){ .fd = -1 };
}

// The characters 0x80 to 0xff of names without a mark for UTF-8: code page 437.
static const uint16_t old_letters[128] = {
	0x00c7, 0x00fc, 0x00e9, 0x00e2, 0x00e4, 0x00e0, 0x00e5, 0x00e7, 0x00ea, 0x00eb, 0x00e8, 0x00ef, 0x00ee, 0x00ec, 0x00c4, 0x00c5,
	0x00c9, 0x00e6, 0x00c6, 0x00f4, 0x00f6, 0x00f2, 0x00fb, 0x00f9, 0x00ff, 0x00d6, 0x00dc, 0x00a2, 0x00a3, 0x00a5, 0x20a7, 0x0192,
	0x00e1, 0x00ed, 0x00f3, 0x00fa, 0x00f1, 0x00d1, 0x00aa, 0x00ba, 0x00bf, 0x2310, 0x00ac, 0x00bd, 0x00bc, 0x00a1, 0x00ab, 0x00bb,
	0x2591, 0x2592, 0x2593, 0x2502, 0x2524, 0x2561, 0x2562, 0x2556, 0x2555, 0x2563, 0x2551, 0x2557, 0x255d, 0x255c, 0x255b, 0x2510,
	0x2514, 0x2534, 0x252c, 0x251c, 0x2500, 0x253c, 0x255e, 0x255f, 0x255a, 0x2554, 0x2569, 0x2566, 0x2560, 0x2550, 0x256c, 0x2567,
	0x2568, 0x2564, 0x2565, 0x2559, 0x2558, 0x2552, 0x2553, 0x256b, 0x256a, 0x2518, 0x250c, 0x2588, 0x2584, 0x258c, 0x2590, 0x2580,
	0x03b1, 0x00df, 0x0393, 0x03c0, 0x03a3, 0x03c3, 0x00b5, 0x03c4, 0x03a6, 0x0398, 0x03a9, 0x03b4, 0x221e, 0x03c6, 0x03b5, 0x2229,
	0x2261, 0x00b1, 0x2265, 0x2264, 0x2320, 0x2321, 0x00f7, 0x2248, 0x00b0, 0x2219, 0x00b7, 0x221a, 0x207f, 0x00b2, 0x25a0, 0x00a0,
};

static bool is_old_name(struct text old, struct text name)
{
	size_t at = 0;

	for (size_t i = 0; i < old.len; i++) {
		const uint8_t c = (uint8_t)old.s[i];
		uint32_t cp;
		size_t bad;
		const size_t n = utf8_decode((const uint8_t *)name.s + at, name.len - at, &cp, &bad);

		if (!n || cp != (c < 0x80 ? c : old_letters[c - 0x80]))
			return false;
		at += n;
	}
	return at == name.len;
}

const struct zip_entry *zip_find(const struct zip *z, struct text name)
{
	for (size_t i = z->count; i-- > 0;) {
		if (text_equal(z->entries[i].name, name))
			return &z->entries[i];
	}
	for (size_t i = z->count; i-- > 0;) {
		if (!z->entries[i].utf8 && is_old_name(z->entries[i].name, name))
			return &z->entries[i];
	}
	return NULL;
}

static enum zip_result read_plain(const struct zip *z, const struct zip_entry *e, uint64_t at, bool (*take)(void *, const uint8_t *, size_t), void *context)
{
	uint8_t *part = malloc(PART);
	enum zip_result r = part ? ZIP_OK : ZIP_UNREADABLE;
	uint32_t crc = 0;

	for (uint64_t left = e->size; r == ZIP_OK && left;) {
		const size_t len = left < PART ? (size_t)left : PART;

		if (!read_at(z, at, part, len)) {
			r = ZIP_UNREADABLE;
		} else {
			crc = zip_sum_add(&z->sum, crc, part, len);
			at += len;
			left -= len;
			if (!take(context, part, len))
				r = ZIP_STOPPED;
		}
	}
	free(part);
	return r == ZIP_OK && crc != e->crc ? ZIP_DAMAGED : r;
}

static enum zip_result read_packed(const struct zip *z, const struct zip_entry *e, uint64_t at, bool (*take)(void *, const uint8_t *, size_t), void *context)
{
	struct buf packed = { 0 };
	struct buf out = { 0 };
	enum zip_result r = ZIP_OK;

	if (e->size > MAX_UNPACKED || e->packed > MAX_UNPACKED)
		return ZIP_DAMAGED;
	if (!buf_reserve(&packed, e->packed ? (size_t)e->packed : 1)) {
		errno = ENOMEM;
		r = ZIP_UNREADABLE;
	} else if (!read_at(z, at, packed.data, (size_t)e->packed)) {
		r = ZIP_UNREADABLE;
	} else if (!deflate_unpack(&out, packed.data, (size_t)e->packed, (size_t)e->size) || out.len != e->size || zip_sum_add(&z->sum, 0, out.data, out.len) != e->crc) {
		r = ZIP_DAMAGED;
	}
	buf_free(&packed);
	for (size_t i = 0; r == ZIP_OK && i < out.len; i += PART) {
		if (!take(context, out.data + i, out.len - i < PART ? out.len - i : PART))
			r = ZIP_STOPPED;
	}
	buf_free(&out);
	return r;
}

enum zip_result zip_read(const struct zip *z, const struct zip_entry *e, bool (*take)(void *context, const uint8_t *data, size_t len), void *context)
{
	uint8_t head[FILE_HEAD_SIZE];
	uint64_t at;

	if (e->at > z->len || z->len - e->at < FILE_HEAD_SIZE)
		return ZIP_DAMAGED;
	if (!read_at(z, e->at, head, sizeof(head)))
		return ZIP_UNREADABLE;
	at = e->at + FILE_HEAD_SIZE + number(head + 26, 2) + number(head + 28, 2);
	if (number(head, 4) != FILE_HEAD || e->encrypted || at > z->len || e->packed > z->len - at)
		return ZIP_DAMAGED;
	if (e->method == 0)
		return e->packed == e->size ? read_plain(z, e, at, take, context) : ZIP_DAMAGED;
	return e->method == 8 ? read_packed(z, e, at, take, context) : ZIP_DAMAGED;
}
