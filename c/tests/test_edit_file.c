// The project files of EDIT mode

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/edit_file.h"

static int failures;

#define CHECK(x) do { if (!(x)) { printf("line %d: %s\n", __LINE__, #x); failures++; } } while (0)

static bool is(struct text t, const char *s)
{
	return text_equal(t, (struct text){ s, strlen(s) });
}

static bool read(const void *s, size_t len, struct edit_reading *r)
{
	char *const copy = malloc(len + 1);
	bool done;

	// (In memory of just that size, for the sanitizers.)
	memcpy(copy, s, len);
	done = edit_file_read((struct text){ copy, len }, r);
	free(copy);
	return done;
}

#define SONG "<song id=\"77\" uuid=\"u&amp;v\"><title> T &amp; U </title><other><title>no</title></other><artist>A<!-- x --></artist><album/>\n<filepath>/x/y.mp3</filepath><title>second</title></song>"
#define EDIT(tempo) "<edit><position><data><section start=\"0\" end=\"8\" songstart=\"0\" songend=\"8\"/>\n<section start=\"8\" end=\"1.2e1\" songstart=\"2\" songend=\"6\"/></data></position>" \
	"<volume><data><section start=\"0\" end=\"4\"/><section start=\"4\" end=\"12\" vol=\"0.5\"/></data></volume><bpm><data><section start=\"0\" end=\"12\" bpm=\"" tempo "\"/></data></bpm>" \
	"<prepared><hotcue><data><element cueid=\"2\" loop=\"0\" in=\"3\" out=\"9\"><appended cueid=\"5\" color=\"12\"><comment>x &lt; y</comment></appended></element><other cueid=\"9\"/>" \
	"<element cueid=\"3\" loop=\"1\" in=\"4\" out=\"8\"/></data></hotcue><memorycue><data/></memorycue>" \
	"<activecensor><data><element in=\"1\" out=\"2\"><appended acid=\"4\" effect=\"1\" on=\"1\"><effectparams 1=\"20\" x=\"5\" 0=\"10\"/></appended></element></data></activecensor></prepared></edit>"
#define GRID "<songgrid length=\"5400\" bpm=\"100\" indexoffset=\"1\"><orggrid indexoffset=\"3\"><data><beat index=\"0\" bpm=\"100\" position=\"300\"/><beat index=\"1\" bpm=\"100\" position=\"900.25\"/></data></orggrid></songgrid>"
#define INFO "<info><app>rekordbox</app><version>2</version></info>"
#define REST "<mastergrid indexoffset=\"1\"><data/></mastergrid>"
#define PALETTE(attributes) "<palette " attributes "><name>N</name>" EDIT("100") "<mastergrid indexoffset=\"2\"/></palette>"
#define FILE_OF(info, track, rest) "<?xml version=\"1.0\"?>\n<project>" info "<tracks><track trackid=\"1\">" track "</track></tracks>" rest "<settings quantizebeat=\"4\"/></project>\n"

static const char file[] = FILE_OF(INFO, SONG EDIT("100") GRID, REST "<palettes>" PALETTE("paletteid=\"9\" order=\"1\"") PALETTE("paletteid=\"-3\" order=\"0\"") "</palettes>");

static void check_file(const struct edit_file *f)
{
	const struct edit_score *const s = &f->score;

	CHECK(f->version == 2 && f->quantize == 4 && f->track == 77 && is(f->uuid, "u&v") && is(f->title, "T & U") && is(f->artist, "A") && is(f->album, "") && is(f->path, "/x/y.mp3"));
	CHECK(f->length_ms == 5400 && f->tempo == 100 && f->first_bar == 3 && f->beat_count == 2 && f->beats[1].ms == 900.25 && f->beats[1].tempo == 100);
	CHECK(s->bar_offset == 1 && s->position.count == 2 && s->volume.count == 2 && s->tempo.count == 1 && s->hot_cues.count == 2 && s->memory_cues.count == 0 && s->censors.count == 1);
	if (s->position.count == 2 && s->volume.count == 2 && s->hot_cues.count == 2 && s->censors.count == 1) {
		const struct edit_section *const p = f->sections + s->position.first;
		const struct edit_section *const v = f->sections + s->volume.first;
		const struct edit_cue *const c = f->cues + s->hot_cues.first;
		const struct edit_censor *const a = f->censors + s->censors.first;

		CHECK(p[1].start == 8 && p[1].end == 12 && p[1].value == 2 && p[1].value_end == 6 && v[0].value == 1 && v[1].value == 0);
		CHECK(c[0].id == 2 && c[0].start == 3 && c[0].end == EDIT_NO_LOOP && c[0].library_id == 5 && c[0].color == 12 && is(c[0].comment, "x < y") && c[1].end == 8 && is(c[1].comment, ""));
		CHECK(a->start == 1 && a->end == 2 && a->id == 4 && a->effect == 1 && a->on && a->parameters.count == 2);
		CHECK(f->parameters[a->parameters.first] == 10 && f->parameters[a->parameters.first + 1] == 20);
	}
	CHECK(f->palette_count == 2);
	if (f->palette_count == 2)
		CHECK(f->palettes[0].id == 0 && f->palettes[1].id == 9 && is(f->palettes[1].name, "N") && f->palettes[1].score.bar_offset == 2 && f->palettes[1].score.position.count == 2);
}

int main(void)
{
	static const char *const wrong[] = {
		"", "x", "<project/>", "<project></project>", "<other></other>" FILE_OF(INFO, SONG EDIT("100") GRID, ""),
		FILE_OF("", SONG EDIT("100") GRID, ""), FILE_OF("<info><version>x</version></info>", SONG EDIT("100") GRID, ""), FILE_OF("<info><version/></info>", SONG EDIT("100") GRID, ""),
		FILE_OF(INFO, EDIT("100") GRID, ""), FILE_OF(INFO, SONG GRID, ""), FILE_OF(INFO, SONG EDIT("100"), ""), FILE_OF(INFO, SONG "<edit/>" GRID, ""),
		FILE_OF(INFO, SONG EDIT("100") "<songgrid length=\"5400\" bpm=\"100\"><orggrid/></songgrid>", ""),
		FILE_OF(INFO, SONG EDIT("100") "<songgrid length=\"5400\"><orggrid><data><beat position=\"0\"/></data></orggrid></songgrid>", ""),
		FILE_OF(INFO, SONG EDIT("100") "<songgrid length=\"1e300\" bpm=\"100\"><orggrid><data><beat position=\"0\"/></data></orggrid></songgrid>", ""),
		FILE_OF(INFO, SONG EDIT("100") "<songgrid length=\"5400\" bpm=\"1e99\"><orggrid><data><beat position=\"0\"/></data></orggrid></songgrid>", ""),
		FILE_OF(INFO, SONG EDIT("100") "<songgrid length=\"5400\" bpm=\"100\"><orggrid><data><beat position=\"1e99\"/></data></orggrid></songgrid>", ""),
		FILE_OF(INFO, SONG EDIT("100") "<songgrid length=\"5400\" bpm=\"100\"><orggrid><data><beat/></data></orggrid></songgrid>", ""),
		FILE_OF(INFO, SONG "<edit><position><data><section start=\"0\" end=\"1e300\" songstart=\"0\" songend=\"1e300\"/></data></position><bpm><data><section start=\"0\" end=\"8\" bpm=\"1\"/></data></bpm></edit>" GRID, ""),
		FILE_OF(INFO, SONG EDIT("100") GRID, "<palettes>" PALETTE("paletteid=\"1\"") "</palettes>"), FILE_OF(INFO, SONG EDIT("100") GRID, "<palettes><palette order=\"0\"><name>n</name></palette></palettes>"),
	};
	struct edit_reading r = { 0 };
	struct edit_reading again = { 0 };
	struct buf out = { 0 };
	struct buf second = { 0 };
	size_t last;

	CHECK(read(file, sizeof(file) - 1, &r));
	check_file(&r.file);
	r.file.score.beats = 12;
	edit_file_write(&out, &r.file);
	CHECK(!out.failed && read(out.data, out.len, &again));
	check_file(&again.file);
	again.file.score.beats = 12;
	edit_file_write(&second, &again.file);
	// (The numbers of the palettes' beats are not in what is read.)
	CHECK(second.len == out.len && memcmp(second.data, out.data, out.len) == 0);
	buf_add_u8(&out, 0);
	if (!out.failed) {
		const char *const s = (const char *)out.data;

		CHECK(strstr(s, "<section start=\"8\" end=\"12\" songstart=\"2\" songend=\"6\"/>") && strstr(s, "loop=\"0\" in=\"3\" out=\"-1.7976931348623157e308\""));
		CHECK(strstr(s, "<effectparams 0=\"10\" 1=\"20\"/>") && strstr(s, "<beat index=\"1\" bpm=\"100\" position=\"900.25\"/>") && strstr(s, "<beat index=\"12\" bpm=\"100\" position=\"7200\"/>"));
		CHECK(!strstr(s, "<beat index=\"13\"") && strstr(s, "<title>T &amp; U</title>") && strstr(s, "<version>2</version>"));
	}
	edit_file_free(&again);

	// Numbers never have an exponent.
	out.len = 0;
	r.file.length_ms = 0;
	r.file.tempo = 1.25e-7;
	r.file.version = 1.5e20;
	edit_file_write(&out, &r.file);
	buf_add_u8(&out, 0);
	CHECK(!out.failed && strstr((const char *)out.data, "bpm=\"0.000000125\"") && strstr((const char *)out.data, "<version>150000000000000000000</version>"));
	edit_file_free(&r);

	last = sizeof(file) - 1 - strlen("</project>\n");
	for (size_t i = 0; i < last; i++) {
		if (read(file, i, &r)) {
			printf("cut off at %zu: taken\n", i);
			failures++;
		}
		edit_file_free(&r);
	}
	for (size_t i = 0; i < sizeof(wrong) / sizeof(wrong[0]); i++) {
		if (read(wrong[i], strlen(wrong[i]), &r)) {
			printf("taken: %s\n", wrong[i]);
			failures++;
		}
		edit_file_free(&r);
	}
	buf_free(&out);
	buf_free(&second);
	printf("%s (EDIT projects)\n", failures ? "failed" : "ok");
	return failures != 0;
}
