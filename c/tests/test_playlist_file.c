// Files with playlists: m3u, pls and the table of rekordbox; and numbers that others wrote.

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/text_number.h"
#include "../src/playlist_file.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static struct text of(const char *s)
{
	return (struct text){ s, strlen(s) };
}

// The entries as one text: path|title|artist|album|genre|key|date|bpm|duration|rating, a line for each.
static const char *read_bytes(enum playlist_format format, const void *data, size_t len)
{
	static char out[4096];
	struct playlist p = { 0 };
	char *const copy = malloc(len + 1);
	size_t n = 0;

	memcpy(copy, data, len);
	CHECK(playlist_read(&p, format, copy, len, of("/lists")));
	free(copy);
	out[0] = 0;
	for (size_t i = 0; i < p.count; i++) {
		const struct playlist_entry *const e = &p.entries[i];
		const struct text texts[] = { e->path, e->title, e->artist, e->album, e->genre, e->key, e->date_added };

		for (size_t k = 0; k < 7; k++)
			n += (size_t)snprintf(out + n, sizeof(out) - n, "%.*s|", (int)texts[k].len, texts[k].len ? texts[k].s : "");
		n += (size_t)snprintf(out + n, sizeof(out) - n, "%g|%g|%d\n", e->bpm, e->duration, e->rating);
	}
	playlist_free(&p);
	return out;
}

static bool reads(enum playlist_format format, const char *s, const char *wanted)
{
	const char *const got = read_bytes(format, s, strlen(s));

	if (strcmp(got, wanted) == 0)
		return true;
	printf("%s\ngives\n%s", s, got);
	return false;
}

static void test_reading(void)
{
	CHECK(reads(PLAYLIST_M3U, "\xef\xbb\xbf#EXTM3U\r\n#EXTINF:321,Ann - One - Two\r\n/m/One.mp3\r\n\r\n# note\r\nsub/./two.mp3\r\n", "/m/One.mp3|One - Two|Ann|||||0|321|0\n/lists/sub/two.mp3|||||||0|0|0\n"));
	CHECK(reads(PLAYLIST_M3U, "#EXTINF:-1 logo=\"x\", Radio \n../a/../b/../../../c.mp3\r\\Music\\x.mp3\rfile:///My%20Music/%zz.mp3\nfile://localhost/a", "/c.mp3|Radio||||||0|0|0\n/lists/Music/x.mp3|||||||0|0|0\n/My Music/%zz.mp3|||||||0|0|0\n/a|||||||0|0|0\n"));
	CHECK(reads(PLAYLIST_M3U, "#EXTINF:12.6,A\n/\xe9.mp3\n", "/\xc3\xa9.mp3|A||||||0|12.6|0\n") && reads(PLAYLIST_M3U, "", "") && reads(PLAYLIST_M3U, "#EXTINF:1\n#EXTINF:", ""));
	CHECK(reads(PLAYLIST_PLS, "[playlist]\nTitle10=Ten\nFile10=ten.mp3\nTitle7=A - B\nTitle7=C\nFile7=/seven\nFile2=/two.mp3\nlength2=5\nTITLE2=x - y\nTitle2=C\nTitle2=B - C\nFile-1=/no\nFile3=\nTitle4=x\nFile=/no\nFilex=/no\nNumberOfEntries=2\nFile2=/second.mp3", "/second.mp3|C|B|||||0|5|0\n/seven|C||||||0|0|0\n/lists/ten.mp3|Ten||||||0|0|0\n"));
	CHECK(reads(PLAYLIST_TXT, "#\tArtwork\tTrack Title\tArtist\tBPM\tTime\r\n1\t\tSong\tSomeone\t128.00\t06:10\r\n\r\n2\n", "|Song|Someone|||||128|370|0\n|||||||0|0|0\n"));
	CHECK(reads(PLAYLIST_TXT, "location\tRATING\tTitle\tkey\tdate added\tTime\tBPM\n/a\t*** \tT\t8A\t2026\t1:02:03\t127,5\n/b\t\xe2\x98\x85\xe2\x98\x85*****", "/a|T||||8A|2026|127.5|3723|3\n/b|||||||0|0|5\n"));
	CHECK(reads(PLAYLIST_TXT, "just some text\nmore", "") && reads(PLAYLIST_TXT, "", "") && reads(PLAYLIST_NONE, "x", ""));
}

static void test_writing(void)
{
	const struct playlist_entry entries[] = {
		{ .path = of("/m/One.mp3"), .title = of("One\nx"), .artist = of("Ann"), .album = of("F\tx"), .genre = of("House"), .key = of("8A"), .date_added = of("2026-01-02"), .bpm = 126, .rating = 3, .duration = 321 },
		{ .path = of("/m/a\nb .mp3"), .title = of("\xf0\x9f\x8e\xb5"), .artist = of(" "), .duration = 59.6, .rating = 9 },
	};
	const char *const wanted[] = {
		"#EXTM3U\n#EXTINF:321,Ann - One x\n/m/One.mp3\n#EXTINF:60,\xf0\x9f\x8e\xb5\nfile://localhost/m/a%0Ab%20.mp3\n",
		"[playlist]\nFile1=/m/One.mp3\nTitle1=Ann - One x\nLength1=321\nFile2=file://localhost/m/a%0Ab%20.mp3\nTitle2=\xf0\x9f\x8e\xb5\nLength2=60\nNumberOfEntries=2\nVersion=2\n",
	};
	struct buf out = { 0 };

	for (int f = PLAYLIST_M3U; f <= PLAYLIST_PLS; f++) {
		out.len = 0;
		playlist_write(&out, f, entries, 2);
		CHECK(text_equal((struct text){ (const char *)out.data, out.len }, of(wanted[f])));
	}
	out.len = 0;
	playlist_write(&out, PLAYLIST_TXT, entries, 2);
	CHECK(out.len > 2 && memcmp(out.data, "\xff\xfe#\0\t\0T\0", 8) == 0);
	CHECK(strcmp(read_bytes(PLAYLIST_TXT, out.data, out.len), "/m/One.mp3|One x|Ann|F x|House|8A|2026-01-02|126|321|3\n/m/a\nb .mp3|\xf0\x9f\x8e\xb5||||||0|60|5\n") == 0);
	// Cut off anywhere
	for (size_t i = 0; i < out.len; i++)
		read_bytes(PLAYLIST_TXT, out.data, i);
	buf_free(&out);
}

static bool name(const char *s, const char *wanted)
{
	struct buf out = { 0 };
	bool same;

	playlist_file_name(&out, of(s));
	same = text_equal((struct text){ (const char *)out.data, out.len }, of(wanted));
	buf_free(&out);
	return same;
}

int main(void)
{
	char longest[400];
	int64_t n = 0;

	CHECK(playlist_format_of(of("/x/a.M3U")) == PLAYLIST_M3U && playlist_format_of(of("a.m3u8")) == PLAYLIST_M3U && playlist_format_of(of("a.pls")) == PLAYLIST_PLS && playlist_format_of(of("a.TXT")) == PLAYLIST_TXT && playlist_format_of(of("a.xml")) == PLAYLIST_NONE && playlist_format_of(of("pls")) == PLAYLIST_NONE);
	test_reading();
	test_writing();
	CHECK(name("A/B: C?.", "A_B_ C_") && name(" . ", "Untitled Playlist") && name("", "Untitled Playlist") && name("a\tb\x7f\xc2\x85" "c\xc3\xa9", "a_b__c\xc3\xa9") && name("x ..", "x"));
	memset(longest, 'x', sizeof(longest));
	memcpy(longest + 199, "\xc3\xa9", 2);
	longest[399] = 0;
	{
		char wanted[200] = "";

		memset(wanted, 'x', 199);
		CHECK(name(longest, wanted));
	}
	CHECK(text_whole(of(" -007 "), &n) && n == -7 && text_whole(of("+5"), &n) && n == 5 && text_whole(of("9223372036854775807"), &n) && n == INT64_MAX);
	CHECK(!text_whole(of(""), &n) && !text_whole(of("-"), &n) && !text_whole(of("1.5"), &n) && !text_whole(of("9223372036854775808"), &n) && !text_whole(of("99999999999999999999"), &n));
	CHECK(text_number(of(" 127,5 ")) == 127.5 && text_number(of("+.5")) == 0.5 && text_number(of("007")) == 7 && text_number(of("0.25")) == 0.25 && text_number(of("5.")) == 5 && text_number(of("-3")) == -3 && text_number(of("1e3")) == 1000);
	CHECK(text_number(of("")) == 0 && text_number(of("x")) == 0 && text_number(of("1e999")) == 0 && text_number(of("nan")) == 0 && text_number(of("1,2,3")) == 0);
	CHECK(text_time(of("5:30")) == 330 && text_time(of("1:02:03")) == 3723 && text_time(of("42")) == 42 && text_time(of("")) == 0 && text_time(of(":")) == 0);
	printf("%s (playlist files)\n", failures ? "failed" : "ok");
	return failures != 0;
}
