// Zip files: making them, reading them and those of other programs, and damaged ones.

#define _GNU_SOURCE

#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "../src/unpack.h"
#include "../src/zip.h"

static int failures;
static char path[] = "/tmp/recordbox-zip-XXXXXX";

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

// Of the program "zip": artwork/ (a folder), artwork/a.txt (compressed) and b (not).
static const char other[] =
	"\x50\x4b\x03\x04\x0a\x00\x00\x00\x00\x00\x00\x00\x21\x58\x00\x00"
	"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x08\x00\x00\x00\x61\x72"
	"\x74\x77\x6f\x72\x6b\x2f\x50\x4b\x03\x04\x14\x00\x00\x00\x08\x00"
	"\x00\x00\x21\x58\x57\x37\x62\x85\x0b\x00\x00\x00\x23\x00\x00\x00"
	"\x0d\x00\x00\x00\x61\x72\x74\x77\x6f\x72\x6b\x2f\x61\x2e\x74\x78"
	"\x74\xcb\x48\xcd\xc9\xc9\x57\xc8\xc0\x47\x02\x00\x50\x4b\x03\x04"
	"\x0a\x00\x00\x00\x00\x00\x00\x00\x21\x58\xcf\x62\x20\x19\x05\x00"
	"\x00\x00\x05\x00\x00\x00\x01\x00\x00\x00\x62\x70\x6c\x61\x69\x6e"
	"\x50\x4b\x01\x02\x1e\x03\x0a\x00\x00\x00\x00\x00\x00\x00\x21\x58"
	"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x08\x00\x00\x00"
	"\x00\x00\x00\x00\x00\x00\x10\x00\xed\x41\x00\x00\x00\x00\x61\x72"
	"\x74\x77\x6f\x72\x6b\x2f\x50\x4b\x01\x02\x1e\x03\x14\x00\x00\x00"
	"\x08\x00\x00\x00\x21\x58\x57\x37\x62\x85\x0b\x00\x00\x00\x23\x00"
	"\x00\x00\x0d\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\xa4\x81"
	"\x26\x00\x00\x00\x61\x72\x74\x77\x6f\x72\x6b\x2f\x61\x2e\x74\x78"
	"\x74\x50\x4b\x01\x02\x1e\x03\x0a\x00\x00\x00\x00\x00\x00\x00\x21"
	"\x58\xcf\x62\x20\x19\x05\x00\x00\x00\x05\x00\x00\x00\x01\x00\x00"
	"\x00\x00\x00\x00\x00\x01\x00\x00\x00\xa4\x81\x5c\x00\x00\x00\x62"
	"\x50\x4b\x05\x06\x00\x00\x00\x00\x03\x00\x03\x00\xa0\x00\x00\x00"
	"\x80\x00\x00\x00\x00\x00";

// As in the backups of older versions of this app, where a file has two fields with 64-bit sizes: hello.txt.
static const char older[] =
	"\x50\x4b\x03\x04\x2d\x00\x00\x00\x00\x00\x00\x00\x21\x00\xac\x2a"
	"\x93\xd8\xff\xff\xff\xff\xff\xff\xff\xff\x09\x00\x14\x00\x68\x65"
	"\x6c\x6c\x6f\x2e\x74\x78\x74\x01\x00\x10\x00\x02\x00\x00\x00\x00"
	"\x00\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x68\x69\x50\x4b\x01"
	"\x02\x2d\x03\x2d\x00\x00\x00\x00\x00\x00\x00\x21\x00\xac\x2a\x93"
	"\xd8\xff\xff\xff\xff\xff\xff\xff\xff\x09\x00\x28\x00\x00\x00\x00"
	"\x00\x00\x00\x00\x00\xa4\x81\x00\x00\x00\x00\x68\x65\x6c\x6c\x6f"
	"\x2e\x74\x78\x74\x01\x00\x10\x00\xff\xff\xff\xff\x00\x00\x00\x00"
	"\xff\xff\xff\xff\x00\x00\x00\x00\x01\x00\x10\x00\x02\x00\x00\x00"
	"\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x50\x4b\x05\x06"
	"\x00\x00\x00\x00\x01\x00\x01\x00\x5f\x00\x00\x00\x3d\x00\x00\x00"
	"\x00\x00";

static bool take(void *context, const uint8_t *data, size_t len)
{
	buf_add(context, data, len);
	return true;
}

static bool stop(void *context, const uint8_t *data, size_t len)
{
	(void)data;
	(void)len;
	return --*(int *)context > 0;
}

static enum zip_result read_named(const struct zip *z, const char *name, struct buf *out)
{
	const struct zip_entry *e = zip_find(z, (struct text){ name, strlen(name) });

	out->len = 0;
	return e ? zip_read(z, e, take, out) : ZIP_DAMAGED;
}

static bool holds(const struct zip *z, const char *name, const char *what, size_t len)
{
	struct buf out = { 0 };
	const bool same = read_named(z, name, &out) == ZIP_OK && out.len == len && (len == 0 || memcmp(out.data, what, len) == 0);

	buf_free(&out);
	return same;
}

static bool write_file(const void *data, size_t len)
{
	const int fd = open(path, O_WRONLY | O_TRUNC);
	const bool done = fd >= 0 && write(fd, data, len) == (ssize_t)len;

	close(fd);
	return done;
}

static size_t load(uint8_t *out, size_t max)
{
	const int fd = open(path, O_RDONLY);
	const ssize_t n = read(fd, out, max);

	close(fd);
	return n > 0 ? (size_t)n : 0;
}

static void test_sum(void)
{
	struct zip_sum s;
	uint32_t sum = 0;
	const uint8_t *text = (const uint8_t *)"123456789";

	zip_sum_start(&s);
	CHECK(zip_sum_add(&s, 0, text, 9) == 0xcbf43926 && zip_sum_add(&s, 0, text, 0) == 0);
	for (size_t i = 0; i < 9; i++)
		sum = zip_sum_add(&s, sum, text + i, 1);
	CHECK(sum == 0xcbf43926);
}

// The three kinds of blocks that compressed data has.
static void test_blocks(void)
{
	static const uint8_t stored[] = { 1, 12, 0, 243, 255, 's', 't', 'o', 'r', 'e', 'd', ' ', 'b', 'l', 'o', 'c', 'k' };
	static const uint8_t fixed[] = {
		43, 74, 77, 206, 47, 74, 73, 202, 175, 80, 40, 78, 204, 45, 200, 73, 45, 194, 160, 115, 50, 139, 75, 144, 8,
		3, 67, 35, 99, 19, 83, 51, 115, 11, 203, 162, 1, 209, 10, 0
	};
	static const uint8_t dynamic[] = {
		37, 142, 1, 138, 69, 49, 8, 3, 207, 26, 104, 160, 66, 81, 208, 188, 251, 111, 252, 91, 74, 177, 58, 38, 121,
		67, 138, 160, 170, 79, 158, 147, 82, 10, 95, 85, 112, 248, 97, 192, 59, 12, 241, 190, 40, 25, 5, 192, 224,
		17, 184, 231, 76, 1, 226, 71, 38, 219, 19, 214, 131, 151, 100, 196, 100, 46, 33, 68, 139, 237, 218, 66, 197,
		180, 150, 79, 237, 131, 82, 129, 93, 46, 6, 120, 135, 53, 101, 179, 161, 180, 13, 48, 215, 69, 17, 142, 228,
		132, 247, 110, 82, 255, 209, 121, 213, 30, 23, 101, 51, 89, 149, 99, 196, 183, 169, 31, 28, 95, 253, 155,
		180, 234, 188, 116, 158, 221, 212, 133, 23, 214, 160, 76, 174, 118, 185, 29, 252, 3
	};
	static const char letters[] = "eeeeeeeeeeeettttttaaaaaooooiinnsshrdlu";
	static const char line[] = "recordbox sampler sampler sampler list list list 0123456789";
	static const uint8_t wrong[] = { 7, 0, 0 };
	struct buf out = { 0 };
	uint64_t x = 12345;

	CHECK(deflate_unpack(&out, stored, sizeof(stored), 12) && text_equal((struct text){ (const char *)out.data, out.len }, TEXT("stored block")));
	out.len = 0;
	CHECK(deflate_unpack(&out, fixed, sizeof(fixed), 1000) && out.len == 3 * (sizeof(line) - 1));
	for (size_t i = 0; i < out.len; i++)
		CHECK(out.data[i] == (uint8_t)line[i % (sizeof(line) - 1)]);
	out.len = 0;
	CHECK(deflate_unpack(&out, dynamic, sizeof(dynamic), 260) && out.len == 260);
	for (size_t i = 0; i < out.len; i++) {
		x = (x * 1103515245 + 12345) & 0x7fffffff;
		CHECK(out.data[i] == (uint8_t)letters[(x >> 16) % (sizeof(letters) - 1)]);
	}
	// Cut short, damaged, and more than there may be.
	for (size_t i = 0; i < sizeof(dynamic); i++) {
		out.len = 0;
		CHECK(!deflate_unpack(&out, dynamic, i, 260));
	}
	out.len = 0;
	CHECK(!deflate_unpack(&out, wrong, sizeof(wrong), 260));
	out.len = 0;
	CHECK(!deflate_unpack(&out, dynamic, sizeof(dynamic), 259));
	buf_free(&out);
}

// `limit`: from where the 64-bit fields are used, which otherwise takes files of 4 GB.
static void test_making(uint64_t limit)
{
	static char large[2500000];
	struct zip_writer w;
	struct zip z;
	int parts = 2;

	for (size_t i = 0; i < sizeof(large); i++)
		large[i] = (char)(i * 7 + i / 999);
	CHECK(zip_create(&w, path));
	w.limit = limit;
	CHECK(zip_begin(&w, TEXT("a")) && zip_add(&w, "one ", 4) && zip_add(&w, "two", 3) && zip_end(&w));
	CHECK(zip_begin(&w, TEXT("gone")) && zip_add(&w, large, 5000) && !zip_begin(&w, TEXT("x")) && zip_undo(&w));
	CHECK(zip_begin(&w, TEXT("empty")) && zip_end(&w) && !zip_begin(&w, TEXT("")));
	CHECK(zip_begin(&w, TEXT("m/\xc3\xa9 large")) && zip_add(&w, large, sizeof(large)) && zip_end(&w));
	CHECK(zip_finish(&w));
	zip_close_writer(&w);

	CHECK(zip_open(&z, path) && z.count == 3 && holds(&z, "a", "one two", 7) && holds(&z, "empty", "", 0) && holds(&z, "m/\xc3\xa9 large", large, sizeof(large)));
	CHECK(!zip_find(&z, TEXT("gone")) && zip_read(&z, &z.entries[2], stop, &parts) == ZIP_STOPPED && parts == 0);
	zip_close(&z);

	// Without anything in it.
	CHECK(zip_create(&w, path) && zip_finish(&w));
	zip_close_writer(&w);
	CHECK(zip_open(&z, path) && z.count == 0);
	zip_close(&z);
}

static void test_others(void)
{
	static uint8_t data[1000];
	const size_t len = sizeof(other) - 1;
	struct zip z;

	CHECK(write_file(other, len) && zip_open(&z, path) && z.count == 3);
	CHECK(holds(&z, "artwork/", "", 0) && holds(&z, "artwork/a.txt", "hello hello hello hello hello hello", 35) && holds(&z, "b", "plain", 5));
	zip_close(&z);
	CHECK(write_file(older, sizeof(older) - 1) && zip_open(&z, path) && z.count == 1 && holds(&z, "hello.txt", "hi", 2));
	zip_close(&z);
	// With something before it, and a comment behind it.
	memset(data, 'x', sizeof(data));
	memcpy(data + 100, other, len);
	data[100 + len - 2] = 50;
	CHECK(write_file(data, 100 + len + 50) && zip_open(&z, path) && holds(&z, "artwork/a.txt", "hello hello hello hello hello hello", 35));
	zip_close(&z);

	CHECK(!zip_open(&z, "/nowhere/x.zip"));
	zip_close(&z);
	CHECK(!zip_open(&z, "/tmp"));
	zip_close(&z);
	CHECK(write_file("not a zip at all, and long enough to be one", 43) && !zip_open(&z, path));
	zip_close(&z);
}

// Names that are not in UTF-8: in the letters of code page 437, and with a field beside it that has it in UTF-8.
static void test_names(void)
{
	static const uint8_t field[] = { 0x75, 0x70, 14, 0, 1 };
	static const char better[] = "b\xc3\xa9tter.x";
	uint8_t data[1000];
	struct zip_writer w;
	struct zip_sum s;
	struct zip z;
	size_t len;
	uint8_t *list;
	uint32_t sum;

	CHECK(zip_create(&w, path) && zip_begin(&w, TEXT("caf\x82 \xe1")) && zip_add(&w, "1", 1) && zip_end(&w) && zip_finish(&w));
	zip_close_writer(&w);
	len = load(data, sizeof(data));
	list = memmem(data, len, "PK\x01\x02", 4);
	CHECK(list && len + 18 < sizeof(data));
	// Without the mark for UTF-8.
	list[9] = 0;
	CHECK(write_file(data, len));
	CHECK(zip_open(&z, path) && holds(&z, "caf\xc3\xa9 \xc3\x9f", "1", 1) && holds(&z, "caf\x82 \xe1", "1", 1) && !zip_find(&z, TEXT("caf\xc3\xa9 ")) && !zip_find(&z, TEXT("caf\xc3\xa9 \xc3\x9f!")));
	zip_close(&z);

	// Behind the name, which has 6 bytes.
	memmove(list + 52 + 18, list + 52, len - (size_t)(list - data) - 52);
	memcpy(list + 52, field, 5);
	zip_sum_start(&s);
	sum = zip_sum_add(&s, 0, list + 46, 6);
	for (int i = 0; i < 4; i++)
		list[57 + i] = (uint8_t)(sum >> 8 * i);
	memcpy(list + 61, better, 9);
	list[30] = 18;
	len += 18;
	data[len - 10] = (uint8_t)(data[len - 10] + 18);
	CHECK(write_file(data, len) && zip_open(&z, path) && holds(&z, better, "1", 1) && !zip_find(&z, TEXT("caf\xc3\xa9 \xc3\x9f")));
	zip_close(&z);
	// It is for another name.
	list[57] ^= 1;
	CHECK(write_file(data, len) && zip_open(&z, path) && !zip_find(&z, (struct text){ better, 9 }) && zip_find(&z, TEXT("caf\xc3\xa9 \xc3\x9f")) && !z.entries[0].link);
	zip_close(&z);
	list[5] = 3;
	list[41] = 0xa1;
	CHECK(write_file(data, len) && zip_open(&z, path) && z.entries[0].link);
	zip_close(&z);
}

// Cut off, or with another byte somewhere: what is read is right, or an error. (The sanitizers look at the rest.)
static void damage(const uint8_t *data, size_t len)
{
	struct buf out = { 0 };
	struct zip z;

	for (size_t i = 0; i < len; i++) {
		CHECK(write_file(data, i) && !zip_open(&z, path));
		zip_close(&z);
	}
	for (size_t i = 0; i < len; i++) {
		static const uint8_t with[] = { 0xff, 0x01, 0x80 };

		for (size_t w = 0; w < sizeof(with); w++) {
			uint8_t copy[2000];

			memcpy(copy, data, len);
			copy[i] ^= with[w];
			CHECK(write_file(copy, len));
			if (zip_open(&z, path)) {
				for (size_t e = 0; e < z.count; e++) {
					out.len = 0;
					if (zip_read(&z, &z.entries[e], take, &out) == ZIP_OK)
						CHECK(out.len == z.entries[e].size && (out.len == 0 || out.len == 2 || out.len == 5 || out.len == 7 || out.len == 35));
				}
			}
			zip_close(&z);
		}
	}
	buf_free(&out);
}

static void test_damage(void)
{
	struct zip_writer w;
	uint8_t data[2000];
	size_t len;

	damage((const uint8_t *)other, sizeof(other) - 1);
	damage((const uint8_t *)older, sizeof(older) - 1);
	CHECK(zip_create(&w, path));
	w.limit = 1;
	CHECK(zip_begin(&w, TEXT("a")) && zip_add(&w, "one two", 7) && zip_end(&w) && zip_begin(&w, TEXT("b")) && zip_add(&w, "plain", 5) && zip_end(&w) && zip_finish(&w));
	zip_close_writer(&w);
	len = load(data, sizeof(data));
	CHECK(len > 300 && len < sizeof(data));
	damage(data, len);
}

int main(void)
{
	const int fd = mkstemp(path);

	if (fd < 0)
		return 1;
	close(fd);
	test_sum();
	test_blocks();
	test_making(UINT32_MAX);
	test_making(1);
	test_making(100);
	test_others();
	test_names();
	test_damage();
	unlink(path);
	printf("%s (zip files)\n", failures ? "failed" : "ok");
	return failures != 0;
}
