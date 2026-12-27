#define _DEFAULT_SOURCE

// Reads music files made here, of every kind that the library knows, and damaged copies of them. With
// --write and a folder it writes the files there, for the comparison with the app's old reader.

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "../src/buf.h"
#include "../src/tags.h"

#define COPIES 1000

static size_t failures;

//
// Parts of files
//

static void add_text(struct buf *b, const char *s)
{
	buf_add(b, s, strlen(s));
}

#define ADD(b, literal) buf_add(b, literal, sizeof(literal) - 1)

static void add_be(struct buf *b, uint64_t v, size_t bytes)
{
	while (bytes-- > 0)
		buf_add_u8(b, (uint8_t)(v >> bytes * 8));
}

static void add_le(struct buf *b, uint64_t v, size_t bytes)
{
	for (size_t i = 0; i < bytes; i++)
		buf_add_u8(b, (uint8_t)(v >> i * 8));
}

static void add_zeros(struct buf *b, size_t n)
{
	while (n-- > 0)
		buf_add_u8(b, 0);
}

static void add_buf(struct buf *b, struct buf *part)
{
	buf_add(b, part->data, part->len);
	buf_free(part);
}

//
// ID3
//

static void add_synchsafe(struct buf *b, size_t v)
{
	for (int i = 3; i >= 0; i--)
		buf_add_u8(b, v >> i * 7 & 0x7f);
}

static void frame_bytes(struct buf *b, int version, const char *id, unsigned flags, const void *data, size_t len)
{
	add_text(b, id);
	if (version == 2) {
		add_be(b, len, 3);
	} else {
		if (version == 4)
			add_synchsafe(b, len);
		else
			add_be(b, len, 4);
		add_be(b, flags, 2);
	}
	buf_add(b, data, len);
}

#define FRAME(b, version, id, literal) frame_bytes(b, version, id, 0, literal, sizeof(literal) - 1)
#define FLAGS(b, version, id, flags, literal) frame_bytes(b, version, id, flags, literal, sizeof(literal) - 1)

static void add_id3(struct buf *b, int version, unsigned flags, struct buf *frames)
{
	add_text(b, "ID3");
	buf_add_u8(b, (uint8_t)version);
	add_be(b, flags, 2);
	add_synchsafe(b, frames->len);
	add_buf(b, frames);
}

static void add_id3v1(struct buf *b, const char *title, const char *comment, unsigned track, unsigned genre)
{
	uint8_t t[128] = "TAG";

	memcpy(t + 3, title, strlen(title));
	memcpy(t + 33, "Old artist", 10);
	memcpy(t + 63, "Old album", 9);
	memcpy(t + 93, "1987", 4);
	memcpy(t + 97, comment, strlen(comment));
	if (track) {
		t[125] = 0;
		t[126] = (uint8_t)track;
	}
	t[127] = (uint8_t)genre;
	buf_add(b, t, sizeof(t));
}

static void ape_item(struct buf *b, const char *key, const char *value, unsigned flags)
{
	add_le(b, strlen(value), 4);
	add_le(b, flags, 4);
	add_text(b, key);
	buf_add_u8(b, 0);
	add_text(b, value);
}

static void ape_edge(struct buf *b, size_t size, unsigned count, unsigned flags)
{
	add_text(b, "APETAGEX");
	add_le(b, 2000, 4);
	add_le(b, size + 32, 4);
	add_le(b, count, 4);
	add_le(b, flags, 4);
	add_zeros(b, 8);
}

static void add_ape(struct buf *b)
{
	struct buf items = { 0 };

	ape_item(&items, "Title", "Ape title", 0);
	ape_item(&items, "ARTIST", "Ape artist", 0);
	ape_item(&items, "Track", "7/9", 0);
	ape_item(&items, "Year", "2001", 0);
	ape_item(&items, "Subtitle", "Ape mix", 0);
	ape_item(&items, "Cover Art (Front)", "xx", 2);
	ape_edge(b, items.len, 6, 0xa0000000);
	buf_add(b, items.data, items.len);
	ape_edge(b, items.len, 6, 0x80000000);
	buf_free(&items);
}

//
// Sound that is silent, or no sound at all
//

// MPEG 1 layer 3, 128 kbit/s, 44100 Hz: 417 bytes, or 418.
static void add_mp3(struct buf *b, size_t frames)
{
	for (size_t i = 0; i < frames; i++) {
		add_be(b, 0xfffb9000 | (i % 2 ? 0x200 : 0), 4);
		add_zeros(b, i % 2 ? 414 : 413);
	}
}

static void add_xing(struct buf *b, uint32_t frames, uint32_t bytes)
{
	add_be(b, 0xfffb9000, 4);
	add_zeros(b, 32);
	add_text(b, "Xing");
	add_be(b, 3, 4);
	add_be(b, frames, 4);
	add_be(b, bytes, 4);
	add_zeros(b, 417 - 52);
}

static void add_vbri(struct buf *b, uint32_t frames, uint32_t bytes)
{
	add_be(b, 0xfffb9000, 4);
	add_zeros(b, 32);
	add_text(b, "VBRI");
	add_zeros(b, 6);
	add_be(b, bytes, 4);
	add_be(b, frames, 4);
	add_zeros(b, 417 - 54);
}

static void add_adts(struct buf *b, size_t frames)
{
	for (size_t i = 0; i < frames; i++) {
		const unsigned len = 300;

		// 44100 Hz, two channels, no checksum.
		add_be(b, 0xfff15080 | len >> 11, 4);
		add_be(b, (len & 0x7ff) << 13 | 0x1ffc, 3);
		add_zeros(b, len - 7);
	}
}

//
// Files
//

static void id3v24(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3T\xc3\xaftle\0second title");
	FRAME(&f, 4, "TPE1", "\0Bj\xf6rk\0");
	FRAME(&f, 4, "TALB", "\1\xff\xfe" "A\0l\0" "b\0u\0m\0\0\0");
	FRAME(&f, 4, "TCON", "\3" "17\0" "6");
	FRAME(&f, 4, "COMM", "\3eng\0A comment");
	FRAME(&f, 4, "COMM", "\3engtype\0Another one");
	FRAME(&f, 4, "TPE2", "\2\0A\0A");
	FRAME(&f, 4, "TPUB", "\3Label");
	FRAME(&f, 4, "TPE4", "\3Remixer");
	FRAME(&f, 4, "TOPE", "\3Original");
	FRAME(&f, 4, "TCOM", "\3" "Composer");
	FRAME(&f, 4, "TEXT", "\3Lyricist");
	FRAME(&f, 4, "TIT1", "\3Group");
	FRAME(&f, 4, "TIT3", "\3Mix");
	FRAME(&f, 4, "TBPM", "\3" "127");
	FRAME(&f, 4, "TKEY", "\3" "8A");
	FRAME(&f, 4, "TDRC", "\3" "2024-05-31T12:30");
	FRAME(&f, 4, "TRCK", "\3" "3/12");
	FRAME(&f, 4, "TPOS", "\3" "1/2");
	FRAME(&f, 4, "TXXX", "\3something\0else");
	FRAME(&f, 4, "APIC", "\3image/png\0\3front\0PNG picture");
	FRAME(&f, 4, "APIC", "\3image/jpeg\0\4back\0JPEG picture");
	add_zeros(&f, 100);
	add_id3(b, 4, 0, &f);
	add_mp3(b, 100);
}

static void id3v23(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 3, "TIT2", "\1\xfe\xff\0T\0i\0t\0l\0e");
	FRAME(&f, 3, "TPE1", "\0Artist");
	FRAME(&f, 3, "TCON", "\0(17)(6)");
	FRAME(&f, 3, "TYER", "\0" "2019");
	FRAME(&f, 3, "TDAT", "\0" "2412");
	FRAME(&f, 3, "TIME", "\0" "2359");
	FRAME(&f, 3, "TRCK", "\0 5 / 6 ");
	FRAME(&f, 3, "COMM", "\1eng\xff\xfe\0\0\xff\xfe" "C\0o\0");
	FRAME(&f, 3, "APIC", "\1image/jpeg\0\3\xff\xfe" "d\0\0\0JPEG picture");
	add_id3(b, 3, 0, &f);
	add_xing(b, 1000, 418000);
	add_mp3(b, 20);
}

static void id3v22(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 2, "TT2", "\0Title 2.2");
	FRAME(&f, 2, "TP1", "\1\xff\xfe" "A\0r\0t\0");
	FRAME(&f, 2, "TAL", "\0Album");
	FRAME(&f, 2, "TCO", "\0((Brackets)");
	FRAME(&f, 2, "TYE", "\0" "1999");
	FRAME(&f, 2, "TRK", "\0" "4");
	FRAME(&f, 2, "TBP", "\0" "98.5");
	FRAME(&f, 2, "COM", "\0eng\0Comment");
	FRAME(&f, 2, "PIC", "\0PNG\3\0PNG picture");
	add_id3(b, 2, 0, &f);
	add_vbri(b, 500, 209000);
	add_mp3(b, 20);
}

// Frames of the oldest kind in a tag of the next, as iTunes once wrote them.
static void id3_mixed(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 3, "TPE1", "\0Artist");
	ADD(&f, "TT2\0\0\0\0\6\0\0\0Title");
	ADD(&f, "TYE\0\0\0\0\5\0\0\0" "2003");
	add_id3(b, 3, 0, &f);
	add_mp3(b, 10);
}

static void id3_two(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3" "First");
	FRAME(&f, 4, "TIT2", "\3");
	FRAME(&f, 4, "TPE1", "\3" "First artist");
	FRAME(&f, 4, "TPE1", "\3" "Second artist");
	add_id3(b, 4, 0, &f);
	FRAME(&f, 4, "TALB", "\3" "Album of the second tag");
	FRAME(&f, 4, "TIT2", "\3Title of the second tag");
	add_id3(b, 4, 0, &f);
	add_mp3(b, 10);
}

// A tag with zero bytes put in, so that nothing in it looks like sound.
static void id3_unsync(struct buf *b)
{
	struct buf f = { 0 };

	FLAGS(&f, 4, "TIT2", 0x0003, "\0\0\0\7\0T\xff\0\xe0tle");
	FLAGS(&f, 4, "TPE1", 0x0040, "\1\3Grouped");
	FRAME(&f, 4, "TALB", "\3" "Album");
	add_id3(b, 4, 0x80, &f);
	add_mp3(b, 10);
}

static void id3_unsync3(struct buf *b)
{
	struct buf f = { 0 };
	struct buf with_zeros = { 0 };

	FRAME(&f, 3, "TIT2", "\1\xff\xfeT\0\xff\0i\0t\0");
	FRAME(&f, 3, "TPE1", "\0Artist");
	for (size_t i = 0; i < f.len; i++) {
		buf_add_u8(&with_zeros, f.data[i]);
		if (f.data[i] == 0xff)
			buf_add_u8(&with_zeros, 0);
	}
	buf_free(&f);
	add_id3(b, 3, 0x80, &with_zeros);
	add_mp3(b, 10);
}

static void add_adler(struct buf *b, const char *s, size_t len)
{
	uint32_t a = 1;
	uint32_t c = 0;

	for (size_t i = 0; i < len; i++) {
		a = (a + (uint8_t)s[i]) % 65521;
		c = (c + a) % 65521;
	}
	add_be(b, c << 16 | a, 4);
}

// The same text as in `long_text`, packed with codes of its own.
static const uint8_t packed_long[] = {
	0x45, 0xd1, 0x31, 0xae, 0x03, 0x31, 0x08, 0x04, 0xd0, 0xe2, 0x5f, 0x64, 0x0f, 0xf0, 0x0b, 0x06,
	0x8c, 0x6d, 0x0e, 0x94, 0x48, 0x91, 0xa2, 0xe4, 0xfe, 0x5d, 0xe4, 0xb1, 0x61, 0xcb, 0x59, 0x63,
	0x78, 0x66, 0xff, 0xde, 0xaf, 0xcf, 0xe3, 0xc2, 0xf5, 0x7d, 0x5e, 0x36, 0xfe, 0x2f, 0x26, 0x5d,
	0x09, 0x6d, 0x9e, 0x68, 0x3c, 0x34, 0x3b, 0xb1, 0xad, 0xe8, 0xa1, 0x27, 0xfa, 0x8a, 0xa1, 0x7e,
	0x62, 0xe7, 0x5d, 0xb3, 0x3c, 0x1e, 0xcc, 0x13, 0x79, 0x7b, 0xae, 0xac, 0xd6, 0xb3, 0x79, 0x30,
	0x47, 0xe4, 0x6c, 0xc8, 0xa6, 0x88, 0xe4, 0x07, 0xda, 0x5a, 0x1b, 0x55, 0x41, 0x9e, 0x9b, 0x66,
	0x0b, 0x10, 0xd8, 0xd5, 0x73, 0x06, 0x48, 0x1c, 0xea, 0x89, 0x00, 0x91, 0xd3, 0x4a, 0x09, 0x32,
	0xa3, 0x8d, 0xaa, 0xd8, 0x4e, 0xe9, 0x51, 0x4d, 0x28, 0x05, 0x62, 0xd6, 0x9c, 0x38, 0x6f, 0xf3,
	0x5a, 0x94, 0x9c, 0x4d, 0x95, 0x56, 0xa9, 0x45, 0x37, 0x54, 0xcd, 0xde, 0xe6, 0x08, 0xc9, 0x3e,
	0x4a, 0x2f, 0xc2, 0x47, 0xce, 0x52, 0x82, 0x15, 0x86, 0xf4, 0xa8, 0xef, 0x3d, 0xa1, 0xc8, 0x4a,
	0xb2, 0xba, 0xdc, 0x35, 0x34, 0x6b, 0x8f, 0xbb, 0xcf, 0xde, 0x6e, 0xc8, 0x3d, 0x8b, 0x66, 0x03,
	0xca, 0x63, 0x72, 0x7e, 0xe7, 0x32, 0xff, 0x00,
};

static void long_text(struct buf *b)
{
	char s[40];

	for (int i = 1; i <= 30; i++) {
		snprintf(s, sizeof(s), "line %d of %d, ", i, i * i * 37);
		add_text(b, s);
	}
}

static void id3_packed(struct buf *b)
{
	// Packed with the codes that are always the same.
	static const uint8_t fixed[] = {
		0x63, 0x0e, 0x48, 0x4c, 0xce, 0x4e, 0x4d, 0x51, 0x28, 0xc9, 0x2c, 0xc9, 0x49, 0xd5, 0x51, 0x28,
		0x80, 0xf2, 0xca, 0x33, 0x93, 0x53, 0xad, 0xe0, 0x3c, 0x90, 0x1c, 0x00,
	};
	static const char title[] = "\3Packed title, packed twice: packed title";
	struct buf f = { 0 };
	struct buf z = { 0 };
	struct buf text = { 0 };

	add_synchsafe(&z, sizeof(title) - 1);
	ADD(&z, "\x78\x9c");
	buf_add(&z, fixed, sizeof(fixed));
	add_adler(&z, title, sizeof(title) - 1);
	frame_bytes(&f, 4, "TIT2", 0x0009, z.data, z.len);
	z.len = 0;

	buf_add_u8(&text, 3);
	long_text(&text);
	add_synchsafe(&z, text.len);
	ADD(&z, "\x78\x9c");
	buf_add(&z, packed_long, sizeof(packed_long));
	add_adler(&z, (const char *)text.data, text.len);
	frame_bytes(&f, 4, "TPE1", 0x0009, z.data, z.len);
	z.len = 0;

	// Not packed, only wrapped.
	ADD(&z, "\0\0\0\6\x78\x9c\1\6\0\xf9\xff\3" "Album");
	add_adler(&z, "\3" "Album", 6);
	frame_bytes(&f, 4, "TALB", 0x0009, z.data, z.len);
	buf_free(&z);
	buf_free(&text);
	add_id3(b, 4, 0, &f);
	add_mp3(b, 10);
}

static void id3_extended(struct buf *b)
{
	struct buf f = { 0 };

	// Its size, one byte of flags, and none set.
	ADD(&f, "\0\0\0\6\1\0");
	FRAME(&f, 4, "TIT2", "\3Title");
	add_id3(b, 4, 0x40, &f);
	add_mp3(b, 10);
}

static void id3_extended3(struct buf *b)
{
	struct buf f = { 0 };

	ADD(&f, "\0\0\0\6\0\0\0\0\0\0");
	FRAME(&f, 3, "TIT2", "\0Title");
	add_id3(b, 3, 0x40, &f);
	add_mp3(b, 10);
}

static void id3_footer(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3Title");

	const size_t len = f.len;

	add_id3(b, 4, 0x10, &f);
	ADD(b, "3DI\4\0\x10");
	add_synchsafe(b, len);
	add_mp3(b, 10);
}

static void id3_late(struct buf *b)
{
	struct buf f = { 0 };

	add_text(b, "something else that is not a tag");
	FRAME(&f, 4, "TIT2", "\3Title");
	add_id3(b, 4, 0, &f);
	add_mp3(b, 10);
}

// One field of each kind that makes the old reader give up on the file.
static void id3_bad(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3Title");
	FRAME(&f, 4, "TDRC", "\3n/a");
	FRAME(&f, 4, "TALB", "\1A\0l\0" "b\0");
	FRAME(&f, 4, "TPE1", "\3Bj\xf6rk");
	FRAME(&f, 4, "TPUB", "\1\xff\xfeL\0a\0b\0\0\xd8");
	FRAME(&f, 4, "TPE4", "\x9wrong");
	FRAME(&f, 4, "TKEY", "\3" "8A");
	add_id3(b, 4, 0, &f);
	add_mp3(b, 10);
}

static void id3_only(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3Title");
	add_id3(b, 4, 0, &f);
}

static void id3_date(struct buf *b, const char *year, const char *day, const char *time)
{
	struct buf f = { 0 };
	struct buf v = { 0 };
	const char *const ids[] = { "TYER", "TDAT", "TIME" };
	const char *const values[] = { year, day, time };

	for (size_t i = 0; i < 3; i++) {
		v.len = 0;
		buf_add_u8(&v, 0);
		add_text(&v, values[i]);
		frame_bytes(&f, 3, ids[i], 0, v.data, v.len);
	}
	buf_free(&v);
	add_id3(b, 3, 0, &f);
	add_mp3(b, 10);
}

static void date_whole(struct buf *b)
{
	id3_date(b, "2020-02-03", "0405", "0607");
}

static void date_wrong(struct buf *b)
{
	id3_date(b, "2020", "9999", "0607");
}

static void date_seconds(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TDRC", "\3" "20240531T123059");
	add_id3(b, 4, 0, &f);
	add_mp3(b, 10);
}

static void old_tag(struct buf *b)
{
	add_mp3(b, 50);
	add_id3v1(b, "Old title", "A comment", 9, 17);
}

static void old_and_ape(struct buf *b)
{
	add_mp3(b, 50);
	add_ape(b);
	add_id3v1(b, "Old title", "A comment that fills its field", 0, 255);
}

static void ape_end(struct buf *b)
{
	add_mp3(b, 50);
	add_ape(b);
}

static void ape_start(struct buf *b)
{
	add_ape(b);
	add_mp3(b, 50);
}

static void mp3_empty(struct buf *b)
{
	add_zeros(b, 700);
	add_mp3(b, 30);
}

static void mp3_junk(struct buf *b)
{
	add_text(b, "no sound \xff\xe0 here \xff\xff");
	add_mp3(b, 30);
	add_text(b, "nor here");
}

static void adts(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3" "AAC title");
	add_id3(b, 4, 0, &f);
	add_adts(b, 60);
	add_id3v1(b, "Old title", "", 0, 1);
}

static void adts_plain(struct buf *b)
{
	add_adts(b, 60);
}

//
// FLAC and OGG
//

static void comment(struct buf *b, const char *text)
{
	add_le(b, strlen(text), 4);
	add_text(b, text);
}

static void add_comments(struct buf *b, const char *const *texts)
{
	size_t n = 0;

	comment(b, "some program");
	while (texts[n])
		n++;
	add_le(b, n, 4);
	for (size_t i = 0; i < n; i++)
		comment(b, texts[i]);
}

static const char *const many_comments[] = {
	"TITLE=T\xc3\xaftle", "artist=Artist", "Album=Album", "GENRE=House", "COMMENT=A = comment", "ALBUMARTIST=AA",
	"ORGANIZATION=Label", "MIXARTIST=Remixer", "COMPOSER=Composer", "LYRICIST=Lyricist", "GROUPING=Group",
	"SUBTITLE=Mix", "DATE=2024-05-31", "BPM=127.5", "INITIALKEY=8A", "TRACKNUMBER=03/12", "DISCNUMBER=1", "TITLE=Second title",
	"no value", "ORIGINALDATE=1999", "BAD=\xff", NULL,
};

static const char *const few_comments[] = { "TITLE=Title", "TRACKNUMBER=A1", "TRACKNUMBER=5", "YEAR=1998", "KEY=Am", "DISCNUMBER=1/2", NULL };

static void picture_block(struct buf *b, const char *mime, const char *picture)
{
	add_be(b, 3, 4);
	add_be(b, strlen(mime), 4);
	add_text(b, mime);
	add_be(b, 5, 4);
	add_text(b, "front");
	add_zeros(b, 16);
	add_be(b, strlen(picture), 4);
	add_text(b, picture);
}

static void flac_block(struct buf *b, unsigned kind, bool last, struct buf *content)
{
	buf_add_u8(b, (uint8_t)(kind | (last ? 0x80 : 0)));
	add_be(b, content->len, 3);
	add_buf(b, content);
}

static void flac_start(struct buf *b)
{
	struct buf info = { 0 };

	add_text(b, "fLaC");
	add_be(&info, 0x10001000, 4);
	add_zeros(&info, 6);
	// 48000 Hz, two channels, 24 bits, and 96000 samples.
	add_be(&info, 48000u << 12 | 1 << 9 | 23 << 4, 4);
	add_be(&info, 96000, 4);
	add_zeros(&info, 16);
	flac_block(b, 0, false, &info);
}

static void flac(struct buf *b)
{
	struct buf c = { 0 };

	flac_start(b);
	add_comments(&c, many_comments);
	flac_block(b, 4, false, &c);
	picture_block(&c, "image/png", "PNG picture");
	flac_block(b, 6, false, &c);
	picture_block(&c, "image/jpeg", "JPEG picture");
	flac_block(b, 6, false, &c);
	add_zeros(&c, 200);
	flac_block(b, 1, true, &c);
	add_zeros(b, 50000);
}

static void flac_few(struct buf *b)
{
	struct buf c = { 0 };

	flac_start(b);
	add_comments(&c, few_comments);
	flac_block(b, 4, true, &c);
	add_zeros(b, 50000);
}

static void flac_id3(struct buf *b)
{
	struct buf f = { 0 };

	FRAME(&f, 4, "TIT2", "\3Title of ID3");
	add_id3(b, 4, 0, &f);
	flac_start(b);
	add_zeros(&f, 10);
	flac_block(b, 1, true, &f);
	add_zeros(b, 50000);
}

static void ogg_page(struct buf *b, uint64_t samples, struct buf *const *packets, size_t count)
{
	struct buf sizes = { 0 };

	for (size_t i = 0; i < count; i++) {
		for (size_t n = packets[i]->len; ; n -= 255) {
			buf_add_u8(&sizes, n < 255 ? (uint8_t)n : 255);
			if (n < 255)
				break;
		}
	}
	ADD(b, "OggS\0\0");
	add_le(b, samples, 8);
	add_zeros(b, 12);
	buf_add_u8(b, (uint8_t)sizes.len);
	add_buf(b, &sizes);
	for (size_t i = 0; i < count; i++)
		add_buf(b, packets[i]);
}

static void add_base64(struct buf *b, const struct buf *from)
{
	static const char digits[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

	for (size_t i = 0; i < from->len; i += 3) {
		const size_t left = from->len - i;
		const uint32_t v = (uint32_t)from->data[i] << 16 | (left > 1 ? (uint32_t)from->data[i + 1] << 8 : 0) | (left > 2 ? from->data[i + 2] : 0);

		for (size_t j = 0; j < 4; j++)
			buf_add_u8(b, (uint8_t)(j <= left ? digits[v >> (18 - 6 * j) & 63] : '='));
	}
}

static void ogg(struct buf *b)
{
	struct buf head = { 0 };
	struct buf comments = { 0 };
	struct buf setup = { 0 };
	struct buf sound = { 0 };
	struct buf picture = { 0 };
	struct buf text = { 0 };
	const char *texts[] = { "TITLE=Ogg title", "ARTIST=Artist", "TRACKNUMBER=2", "x", NULL };

	ADD(&head, "\1vorbis\0\0\0\0\2");
	add_le(&head, 44100, 4);
	add_le(&head, 0, 4);
	add_le(&head, 192000, 4);
	add_le(&head, 0, 4);
	ADD(&head, "\xb8\1");
	ogg_page(b, 0, (struct buf *[]){ &head }, 1);

	add_text(&text, "METADATA_BLOCK_PICTURE=");
	picture_block(&picture, "image/png", "PNG picture");
	add_base64(&text, &picture);
	buf_add_u8(&text, 0);
	buf_free(&picture);
	texts[3] = (const char *)text.data;
	ADD(&comments, "\3vorbis");
	add_comments(&comments, texts);
	ADD(&comments, "\1");
	ADD(&setup, "\5vorbis");
	add_zeros(&setup, 300);
	ogg_page(b, 0, (struct buf *[]){ &comments, &setup }, 2);
	for (uint64_t i = 1; i <= 4; i++) {
		add_zeros(&sound, 1000);
		ogg_page(b, i * 44100, (struct buf *[]){ &sound }, 1);
	}
	buf_free(&text);
}

//
// WAV and AIFF
//

static void chunk(struct buf *b, bool big_endian, const char *id, struct buf *content)
{
	const bool odd = content->len % 2;

	add_text(b, id);
	if (big_endian)
		add_be(b, content->len, 4);
	else
		add_le(b, content->len, 4);
	add_buf(b, content);
	if (odd)
		buf_add_u8(b, 0);
}

static void wav_start(struct buf *b, unsigned kind, unsigned bits)
{
	struct buf c = { 0 };

	ADD(b, "RIFF\0\0\0\0WAVE");
	add_le(&c, kind, 2);
	add_le(&c, 2, 2);
	add_le(&c, 48000, 4);
	add_le(&c, 48000 * 2 * ((bits + 7) / 8), 4);
	add_le(&c, 2 * ((bits + 7) / 8), 2);
	add_le(&c, bits, 2);
	if (kind == 0xfffe) {
		add_le(&c, 22, 2);
		add_le(&c, 20, 2);
		add_le(&c, 3, 4);
		ADD(&c, "\1\0\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71");
	}
	chunk(b, false, "fmt ", &c);
}

static void wav(struct buf *b)
{
	static const char *const fields[][2] = {
		{ "INAM", "Wave title" }, { "IART", "Artist" }, { "IPRD", "Album" }, { "IGNR", "House" }, { "ICMT", "Comment" },
		{ "ICRD", "2024-05-31" }, { "ITRK", "11" }, { "ISFT", "Program" },
	};
	struct buf c = { 0 };
	struct buf list = { 0 };

	wav_start(b, 1, 16);
	add_text(&list, "INFO");
	for (size_t i = 0; i < sizeof(fields) / sizeof(*fields); i++) {
		add_text(&c, fields[i][1]);
		buf_add_u8(&c, 0);
		chunk(&list, false, fields[i][0], &c);
	}
	chunk(b, false, "LIST", &list);
	add_zeros(&c, 48000);
	chunk(b, false, "data", &c);
}

static void wav_id3(struct buf *b)
{
	struct buf c = { 0 };
	struct buf f = { 0 };

	wav_start(b, 0xfffe, 24);
	add_zeros(&c, 72000);
	chunk(b, false, "data", &c);
	add_text(&c, "INFOINAM\6");
	ADD(&c, "\0\0\0Wave\0\0");
	chunk(b, false, "LIST", &c);
	FRAME(&f, 3, "TIT2", "\0Title of ID3");
	FRAME(&f, 3, "TKEY", "\0" "8A");
	add_id3(&c, 3, 0, &f);
	chunk(b, false, "id3 ", &c);
}

static void aiff_start(struct buf *b, const char *kind)
{
	struct buf c = { 0 };

	ADD(b, "FORM\0\0\0\0");
	add_text(b, kind);
	add_be(&c, 2, 2);
	add_be(&c, 22050, 4);
	add_be(&c, 16, 2);
	// 44100
	ADD(&c, "\x40\x0e\xac\x44\0\0\0\0\0\0");
	if (strcmp(kind, "AIFC") == 0)
		ADD(&c, "NONE\0\0");
	chunk(b, true, "COMM", &c);
}

static void aiff(struct buf *b)
{
	struct buf c = { 0 };

	aiff_start(b, "AIFF");
	add_text(&c, "Aiff title");
	chunk(b, true, "NAME", &c);
	add_text(&c, "Aiff artist");
	chunk(b, true, "AUTH", &c);
	add_be(&c, 1, 2);
	add_be(&c, 0, 6);
	add_be(&c, 8, 2);
	add_text(&c, "Remarked");
	chunk(b, true, "COMT", &c);
	add_zeros(&c, 88200);
	chunk(b, true, "SSND", &c);
}

static void aiff_id3(struct buf *b)
{
	struct buf c = { 0 };
	struct buf f = { 0 };

	aiff_start(b, "AIFC");
	add_zeros(&c, 88200);
	chunk(b, true, "SSND", &c);
	FRAME(&f, 4, "TIT2", "\3Title of ID3");
	add_id3(&c, 4, 0, &f);
	chunk(b, true, "ID3 ", &c);
}

//
// MP4
//

static void atom(struct buf *b, const char *id, struct buf *content)
{
	add_be(b, content->len + 8, 4);
	add_text(b, id);
	add_buf(b, content);
}

static void mp4_data(struct buf *b, unsigned type, const void *data, size_t len)
{
	struct buf c = { 0 };

	add_be(&c, type, 4);
	add_zeros(&c, 4);
	buf_add(&c, data, len);
	atom(b, "data", &c);
}

#define ITEM(list, id, type, literal) mp4_item(list, id, type, literal, sizeof(literal) - 1)

static void mp4_item(struct buf *list, const char *id, unsigned type, const char *data, size_t len)
{
	struct buf item = { 0 };
	struct buf name = { 0 };

	if (strlen(id) != 4) {
		add_zeros(&name, 4);
		add_text(&name, "com.apple.iTunes");
		atom(&item, "mean", &name);
		add_zeros(&name, 4);
		add_text(&name, id);
		atom(&item, "name", &name);
	}
	mp4_data(&item, type, data, len);
	atom(list, strlen(id) != 4 ? "----" : id, &item);
}

static void mp4_track(struct buf *b, bool alac)
{
	struct buf c = { 0 };
	struct buf entry = { 0 };
	struct buf stbl = { 0 };
	struct buf minf = { 0 };
	struct buf mdia = { 0 };
	struct buf trak = { 0 };

	add_zeros(&c, 12);
	add_be(&c, 44100, 4);
	add_be(&c, 88200, 4);
	add_zeros(&c, 4);
	atom(&mdia, "mdhd", &c);
	add_zeros(&c, 8);
	add_text(&c, "soun");
	add_zeros(&c, 13);
	atom(&mdia, "hdlr", &c);

	add_zeros(&entry, 16);
	add_be(&entry, 2, 2);
	add_be(&entry, 16, 2);
	add_zeros(&entry, 4);
	add_be(&entry, 44100u << 16, 4);
	if (alac) {
		add_be(&c, 0, 4);
		add_be(&c, 4096, 4);
		ADD(&c, "\0\x18\x28\x0a\x0e\2\0\xff");
		add_zeros(&c, 4);
		add_be(&c, 1411000, 4);
		add_be(&c, 96000, 4);
		atom(&entry, "alac", &c);
	} else {
		ADD(&c, "\0\0\0\0\3\x19\0\1\0\4\x11\x40\x15\0\0\0");
		add_be(&c, 256000, 4);
		add_be(&c, 256000, 4);
		// AAC, 48000 Hz.
		ADD(&c, "\5\2\x11\x90\6\1\2");
		atom(&entry, "esds", &c);
	}
	add_be(&c, 0, 4);
	add_be(&c, 1, 4);
	atom(&c, alac ? "alac" : "mp4a", &entry);
	atom(&stbl, "stsd", &c);
	add_be(&c, 0, 4);
	add_be(&c, 1, 4);
	add_be(&c, alac ? 88200 : 86, 4);
	add_be(&c, alac ? 1 : 1024, 4);
	atom(&stbl, "stts", &c);
	atom(&minf, "stbl", &stbl);
	atom(&mdia, "minf", &minf);
	atom(&trak, "mdia", &mdia);
	atom(b, "trak", &trak);
}

static void mp4_file(struct buf *b, bool alac, bool full, struct buf *list)
{
	struct buf c = { 0 };
	struct buf meta = { 0 };
	struct buf udta = { 0 };
	struct buf moov = { 0 };

	ADD(&c, "M4A \0\0\2\0M4A isom");
	atom(b, "ftyp", &c);
	add_zeros(&c, 100);
	atom(&moov, "mvhd", &c);
	mp4_track(&moov, alac);
	if (full)
		add_zeros(&meta, 4);
	add_zeros(&c, 8);
	add_text(&c, "mdirappl");
	add_zeros(&c, 9);
	atom(&meta, "hdlr", &c);
	atom(&meta, "ilst", list);
	atom(&udta, "meta", &meta);
	atom(&moov, "udta", &udta);
	atom(b, "moov", &moov);
	add_zeros(&c, 60000);
	atom(b, "mdat", &c);
}

static void mp4(struct buf *b)
{
	struct buf list = { 0 };

	ITEM(&list, "\xa9nam", 1, "Mp4 t\xc3\xaftle");
	ITEM(&list, "\xa9" "ART", 2, "\0A\0r\0t");
	ITEM(&list, "\xa9" "alb", 1, "Album");
	ITEM(&list, "\xa9" "cmt", 1, "Comment");
	ITEM(&list, "aART", 1, "AA");
	ITEM(&list, "\xa9wrt", 1, "Composer");
	ITEM(&list, "\xa9grp", 1, "Group");
	ITEM(&list, "\xa9" "day", 1, "2024-05-31T07:00:00Z");
	ITEM(&list, "gnre", 0, "\0\x12");
	ITEM(&list, "trkn", 0, "\0\0\0\5\0\x0c\0\0");
	ITEM(&list, "disk", 0, "\0\0\0\1\0\2");
	ITEM(&list, "tmpo", 21, "\0\x80");
	ITEM(&list, "covr", 14, "PNG picture");
	ITEM(&list, "LABEL", 1, "Label");
	ITEM(&list, "REMIXER", 1, "Remixer");
	ITEM(&list, "SUBTITLE", 1, "Mix");
	ITEM(&list, "initialkey", 1, "8A");
	ITEM(&list, "BPM", 1, "127.5");
	ITEM(&list, "\xa9nam", 1, "Second title");
	mp4_file(b, false, true, &list);
}

static void mp4_alac(struct buf *b)
{
	struct buf list = { 0 };

	ITEM(&list, "\xa9nam", 1, "Title");
	ITEM(&list, "\xa9gen", 1, "Own genre");
	ITEM(&list, "gnre", 0, "\0\x12");
	ITEM(&list, "tmpo", 21, "\0\x8c");
	ITEM(&list, "covr", 13, "JPEG picture");
	mp4_file(b, true, false, &list);
}

static void nothing(struct buf *b)
{
	add_text(b, "Not music at all, but a text.");
}

//
// Checks
//

struct made {
	const char *name;
	void (*make)(struct buf *b);
	const char *want;		// NULL when it cannot be read
	bool lost;				// the old reader does not read it, or not all of it
};

static const struct made files[] = {
	{ "24.mp3", id3v24, "T\xc3\xaftle|Bj\xc3\xb6rk|Album|Rock|A comment|AA|Label|Remixer|Original|Composer|Lyricist|Group|Mix|2024-05-31T12:30|127|8A|2024|3|1|PNG picture+|2609 ms|44100 Hz|128 kbit/s|0", false },
	{ "23.mp3", id3v23, "Title|Artist||Rock|Co|||||||||2019-12-24T23:59|||2019|5|0|JPEG picture|26122 ms|44100 Hz|128 kbit/s|0", false },
	{ "22.mp3", id3v22, "Title 2.2|Art|Album|(Brackets)|Comment|||||||||1999|98.5||1999|4|0|PNG picture+|13061 ms|44100 Hz|128 kbit/s|0", false },
	{ "mixed.mp3", id3_mixed, "Title|Artist||||||||||||2003|||2003|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "two.mp3", id3_two, "Title of the second tag|Second artist|Album of the second tag||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "unsync24.mp3", id3_unsync, "T\xc3\xbf\xc3\xa0tle|Grouped|Album||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", true },
	{ "unsync23.mp3", id3_unsync3, "T\xc3\xbfit|Artist|||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "packed.mp3", id3_packed, "Packed title, packed twice: packed title|@|Album||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "extended24.mp3", id3_extended, "Title||||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "extended23.mp3", id3_extended3, "Title||||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", true },
	{ "footer.mp3", id3_footer, "Title||||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "late.mp3", id3_late, "Title||||||||||||||||0|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "bad.mp3", id3_bad, "Title|Bj\xc3\xb6rk|Alb||||Lab\xef\xbf\xbd|||||||||8A|0|0|0||261 ms|44100 Hz|128 kbit/s|0", true },
	{ "only.mp3", id3_only, "Title||||||||||||||||0|0|0||0 ms|0 Hz|0 kbit/s|0", true },
	{ "date.mp3", date_whole, "|||||||||||||2020-02-03|||2020|0|0||261 ms|44100 Hz|128 kbit/s|0", true },
	{ "date-wrong.mp3", date_wrong, "|||||||||||||2020|||2020|0|0||261 ms|44100 Hz|128 kbit/s|0", true },
	{ "date-seconds.mp3", date_seconds, "|||||||||||||2024-05-31T12:30:59|||2024|0|0||261 ms|44100 Hz|128 kbit/s|0", false },
	{ "old.mp3", old_tag, "Old title|Old artist|Old album|Rock|A comment||||||||||||1987|9|0||1305 ms|44100 Hz|128 kbit/s|0", false },
	{ "old-ape.mp3", old_and_ape, "Old title|Old artist|Old album||A comment that fills its field||||||||||||1987|0|0||1305 ms|44100 Hz|128 kbit/s|0", false },
	{ "ape.mp3", ape_end, "Ape title|Ape artist|||||||||||Ape mix||||2001|7|0||1305 ms|44100 Hz|128 kbit/s|0", false },
	{ "ape-start.mp3", ape_start, "Ape title|Ape artist|||||||||||Ape mix||||2001|7|0||1305 ms|44100 Hz|128 kbit/s|0", false },
	{ "zeros.mp3", mp3_empty, "||||||||||||||||0|0|0||783 ms|44100 Hz|128 kbit/s|0", false },
	{ "junk.mp3", mp3_junk, "||||||||||||||||0|0|0||757 ms|44100 Hz|128 kbit/s|0", false },
	{ "id3.aac", adts, "AAC title||||||||||||||||0|0|0||1440 ms|44100 Hz|100 kbit/s|0", false },
	{ "plain.aac", adts_plain, "||||||||||||||||0|0|0||1440 ms|44100 Hz|100 kbit/s|0", false },
	{ "many.flac", flac, "T\xc3\xaftle|Artist|Album|House|A = comment|AA|Label|Remixer||Composer|Lyricist|Group|Mix|2024-05-31|127.5|8A|2024|3|1|PNG picture+|2000 ms|48000 Hz|200 kbit/s|24", false },
	{ "few.flac", flac_few, "Title|||||||||||||||Am|1998|5|0||2000 ms|48000 Hz|200 kbit/s|24", false },
	{ "id3.flac", flac_id3, "Title of ID3||||||||||||||||0|0|0||2000 ms|48000 Hz|200 kbit/s|24", false },
	{ "picture.ogg", ogg, "Ogg title|Artist|||||||||||||||0|2|0|PNG picture+|4000 ms|44100 Hz|192 kbit/s|0", false },
	{ "info.wav", wav, "Wave title|Artist|Album|House|Comment|||||||||2024-05-31|||2024|11|0||250 ms|48000 Hz|1536 kbit/s|16", false },
	{ "id3.wav", wav_id3, "Title of ID3|||||||||||||||8A|0|0|0||250 ms|48000 Hz|2304 kbit/s|20", false },
	{ "text.aiff", aiff, "Aiff title|Aiff artist|||Remarked||||||||||||0|0|0||500 ms|44100 Hz|1411 kbit/s|16", false },
	{ "id3.aif", aiff_id3, "Title of ID3||||||||||||||||0|0|0||500 ms|44100 Hz|1411 kbit/s|16", false },
	{ "aac.m4a", mp4, "Mp4 t\xc3\xaftle|Art|Album|Rock|Comment|AA|Label|Remixer||Composer||Group|Mix|2024-05-31T07:00:00Z|127.5|8A|2024|5|1|PNG picture+|2000 ms|48000 Hz|240 kbit/s|0", false },
	{ "alac.m4a", mp4_alac, "Title|||Own genre|||||||||||140||0|0|0|JPEG picture|2000 ms|96000 Hz|1411 kbit/s|24", false },
	{ "text.mp3", nothing, NULL, false },
	{ "text.flac", nothing, NULL, false },
	{ "text.ogg", nothing, NULL, false },
	{ "text.wav", nothing, NULL, false },
	{ "text.aiff", nothing, NULL, false },
	{ "text.m4a", nothing, NULL, false },
	{ "text.txt", nothing, NULL, false },
};

static void describe(struct buf *out, const struct tags *t)
{
	char s[160];
	struct buf all = { 0 };

	long_text(&all);
	for (size_t i = 0; i < TAG_YEAR; i++) {
		if (t->texts[i].len == all.len && memcmp(t->texts[i].data, all.data, all.len) == 0)
			add_text(out, "@");
		else
			buf_add(out, t->texts[i].data, t->texts[i].len);
		add_text(out, "|");
	}
	snprintf(s, sizeof(s), "%u|%u|%u|", t->year, t->track, t->disc);
	add_text(out, s);
	buf_add(out, t->picture.data, t->picture.len);
	snprintf(s, sizeof(s), "%s|%llu ms|%u Hz|%u kbit/s|%u", t->png ? "+" : "", (unsigned long long)t->duration_ms, t->sample_rate, t->bitrate, t->bit_depth);
	add_text(out, s);
	buf_add_u8(out, 0);
	buf_free(&all);
}

static bool write_file(const char *path, const uint8_t *data, size_t len)
{
	FILE *f = fopen(path, "wb");
	bool ok;

	if (!f)
		return false;
	ok = fwrite(data, 1, len, f) == len;
	return fclose(f) == 0 && ok;
}

static void check(const struct made *made, const char *path)
{
	struct tags t;
	struct buf got = { 0 };
	const bool ok = tags_load(&t, path);

	if (ok)
		describe(&got, &t);
	if (ok != (made->want != NULL) || (ok && strcmp((const char *)got.data, made->want) != 0)) {
		printf("%s:\n  got  %s\n  want %s\n", made->name, ok ? (const char *)got.data : "nothing", made->want ? made->want : "nothing");
		failures++;
	}
	tags_free(&t);
	buf_free(&got);
}

static uint32_t roll(uint32_t n)
{
	static uint64_t state = 88172645463325252u;

	state ^= state << 13;
	state ^= state >> 7;
	state ^= state << 17;
	return (uint32_t)(state >> 16) % n;
}

static bool is_utf8(const struct buf *b)
{
	for (size_t at = 0; at < b->len;) {
		uint32_t c;
		size_t bad;
		const size_t n = utf8_decode(b->data + at, b->len - at, &c, &bad);

		if (!n)
			return false;
		at += n;
	}
	return true;
}

// Copies that are damaged in a few places, mostly near the start, where the tags are.
static void damage(const struct buf *b, const char *path)
{
	uint8_t *copy = malloc(b->len);

	if (!copy)
		abort();
	for (size_t i = 0; i < COPIES; i++) {
		const uint32_t whole = (uint32_t)b->len;
		size_t len = whole;
		struct tags t;

		memcpy(copy, b->data, b->len);
		for (uint32_t n = roll(4) + 1; n > 0; n--) {
			const uint32_t near = roll(4) && whole > 600 ? 600 : whole;

			copy[roll(8) ? roll(near) : whole - 1 - roll(near)] = (uint8_t)(roll(3) ? roll(256) : roll(2) ? 0xff : 0);
		}
		if (roll(5) == 0)
			len = roll(whole);
		if (!write_file(path, copy, len))
			abort();
		tags_load(&t, path);
		for (size_t j = 0; j < TAG_TEXTS; j++) {
			if (!is_utf8(&t.texts[j])) {
				printf("copy %zu of %s: a text that is not UTF-8\n", i, path);
				failures++;
			}
		}
		tags_free(&t);
	}
	free(copy);
}

int main(int argc, char **argv)
{
	const bool only_write = argc == 3 && strcmp(argv[1], "--write") == 0;
	char dir[256] = "/tmp/recordbox-tags-XXXXXX";
	char path[512];

	if (argc != 1 && !only_write) {
		fprintf(stderr, "usage: %s [--write folder]\n", argv[0]);
		return 2;
	}
	if (only_write)
		snprintf(dir, sizeof(dir), "%s", argv[2]);
	else if (!mkdtemp(dir))
		return 1;
	for (size_t i = 0; i < sizeof(files) / sizeof(*files); i++) {
		struct buf b = { 0 };

		files[i].make(&b);
		// Those that the old reader reads otherwise are easy to know by their name.
		snprintf(path, sizeof(path), "%s/%s%s", dir, only_write && files[i].lost ? "lost-" : "", files[i].name);
		if (b.failed || !write_file(path, b.data, b.len)) {
			fprintf(stderr, "%s: cannot be written\n", path);
			return 1;
		}
		if (!only_write) {
			check(&files[i], path);
			damage(&b, path);
			unlink(path);
		}
		buf_free(&b);
	}
	if (only_write)
		return 0;
	rmdir(dir);
	printf("%zu music files and %zu damaged copies, %zu failures\n", sizeof(files) / sizeof(*files), sizeof(files) / sizeof(*files) * COPIES, failures);
	return failures != 0;
}
