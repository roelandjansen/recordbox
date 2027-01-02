// SHA-256

#define _POSIX_C_SOURCE 200809L

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "../src/hash.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool same(const uint8_t code[HASH_LEN], const char *want)
{
	char s[HASH_LEN * 2 + 1];

	for (int i = 0; i < HASH_LEN; i++)
		snprintf(s + i * 2, 3, "%02x", code[i]);
	return strcmp(s, want) == 0;
}

static bool is(const char *text, size_t times, const char *want)
{
	uint8_t code[HASH_LEN];
	struct hash h;

	hash_start(&h);
	for (size_t i = 0; i < times; i++)
		hash_add(&h, text, strlen(text));
	hash_end(&h, code);
	return same(code, want);
}

static void check_file(void)
{
	char path[] = "/tmp/hash_XXXXXX";
	uint8_t code[HASH_LEN];
	FILE *f;
	const int fd = mkstemp(path);

	CHECK(fd >= 0);
	f = fdopen(fd, "w");
	if (f) {
		for (int i = 0; i < 1000000; i++)
			fputc('a', f);
		fclose(f);
	}
	CHECK(hash_file(path, code) && same(code, "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"));
	unlink(path);
	errno = 0;
	CHECK(!hash_file(path, code) && errno == ENOENT);
	CHECK(!hash_file("/tmp", code) && errno == EISDIR);
}

int main(void)
{
	static uint8_t data[64 * 300];
	uint8_t whole[HASH_LEN];

	// The examples of the standard
	CHECK(is("", 0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
	CHECK(is("abc", 1, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
	CHECK(is("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq", 1, "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"));
	CHECK(is("a", 1000000, "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"));

	for (size_t i = 0; i < sizeof(data); i++)
		data[i] = (uint8_t)(i * i * 31 + i / 7);
	// In pieces, and every length around that of a block
	for (size_t len = 0; len < 200; len++) {
		struct hash h;

		hash_start(&h);
		hash_add(&h, data, len);
		hash_end(&h, whole);
		for (size_t piece = 1; piece < 130; piece += 13) {
			uint8_t code[HASH_LEN];

			hash_start(&h);
			for (size_t at = 0; at < len; at += piece)
				hash_add(&h, data + at, len - at < piece ? len - at : piece);
			hash_end(&h, code);
			CHECK(memcmp(code, whole, HASH_LEN) == 0);
		}
	}
	check_file();
	printf("%s (hash)\n", failures ? "failed" : "ok");
	return failures != 0;
}
