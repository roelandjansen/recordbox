// What belongs to an enlarged waveform. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/wave_view.h"
#include "fake_panel.h"

static struct text *text;
static int family;
static struct seen s;

static struct panel new_panel(float x, float y)
{
	s = (struct seen){ .click = { x, y } };
	return (struct panel){ .text = text, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };
}

#define T(s) { s, sizeof(s) - 1 }

#define RED 0xc81e5a
#define GREEN 0x28e214

static const struct wave_beat BEATS[] = { { 9, false }, { 10, true }, { 11, false } };

static struct wave_view some(uint32_t form, const struct overview_cue *cues, size_t count)
{
	return (struct wave_view){ .form = form, .state = WAVE_READY, .middle = 210, .position = 10, .scale = 50, .length = 60,
		.beats = BEATS, .beat_count = 3, .count = T("1.1"), .cue = 10, .cues = cues, .cue_count = count };
}

// The colour of what was drawn last over this place, or 0. Letters and what is half clear do not count.
static uint32_t color_at(const struct panel *p, float x, float y)
{
	uint32_t c = 0;

	for (uint32_t part = 0; part < p->part_count; part++) {
		const size_t end = part + 1 < p->part_count ? p->parts[part + 1].start : p->mesh.index_count;
		const struct rect in = p->parts[part].inside;

		if (p->parts[part].picture != PANEL_COLORS || (p->parts[part].cut && !(x >= in.x0 && x <= in.x1 && y >= in.y0 && y <= in.y1)))
			continue;
		for (size_t i = p->parts[part].start; i + 2 < end; i += 3) {
			const struct vertex *v[3];
			float side[3];

			for (int n = 0; n < 3; n++)
				v[n] = &p->mesh.vertices[p->mesh.indices[i + (size_t)n]];
			for (int n = 0; n < 3; n++) {
				const struct vertex *a = v[n], *b = v[(n + 1) % 3];

				side[n] = (b->x - a->x) * (y - a->y) - (b->y - a->y) * (x - a->x);
			}
			if (v[0]->color.a == 255 && ((side[0] > 0 && side[1] > 0 && side[2] > 0) || (side[0] < 0 && side[1] < 0 && side[2] < 0)))
				c = (uint32_t)v[0]->color.r << 16 | (uint32_t)v[0]->color.g << 8 | v[0]->color.b;
		}
	}
	return c;
}

static void finish(struct panel *p)
{
	CHECK(!p->mesh.failed && p->part_count >= 1 && p->part_count < PANEL_PARTS);
	mesh_free(&p->mesh);
}

// Every form has its marks at its own edge.
static void test_forms(void)
{
	const struct overview_cue cue = { 10.5, 0, 0, color_rgb(GREEN) };
	const struct rect r = { 10, 100, 410, 200 }, lane = { 10, 10, 110, 410 };
	struct wave_view v = some(WAVE_WHOLE, &cue, 1);
	struct panel p = new_panel(0, 0);

	// Red marks of a bar at both edges, the cue at the bottom, and the line where it plays.
	v.position = 11;
	v.cue = 14;
	wave_view_show(&p, r, &v);
	CHECK(strcmp(s.written, "1.1|") == 0 && s.controls == 1);
	CHECK(color_at(&p, 160.4f, 101) == 0xff0000 && color_at(&p, 160.4f, 199) == 0xff0000 && color_at(&p, 160.4f, 150) == 0xffffff);
	CHECK(color_at(&p, 185, 196) == GREEN && color_at(&p, 185, 104) != GREEN && color_at(&p, 210, 150) == 0xe0e0e0);
	finish(&p);

	v.form = WAVE_UP;
	p = new_panel(0, 0);
	wave_view_show(&p, r, &v);
	CHECK(color_at(&p, 160.4f, 101) == 0xff0000 && color_at(&p, 160.4f, 199) != 0xff0000 && color_at(&p, 160.4f, 150) == 0xffffff && color_at(&p, 185, 197) == GREEN);
	finish(&p);

	v.form = WAVE_DOWN;
	p = new_panel(0, 0);
	wave_view_show(&p, r, &v);
	CHECK(color_at(&p, 160.4f, 199) == 0xff0000 && color_at(&p, 160.4f, 101) != 0xff0000 && color_at(&p, 160.4f, 150) == 0xffffff && color_at(&p, 185, 103) == GREEN);
	finish(&p);

	v.form = WAVE_UPRIGHT;
	p = new_panel(0, 0);
	wave_view_show(&p, lane, &v);
	CHECK(color_at(&p, 12, 160.4f) == 0xff0000 && color_at(&p, 60, 160.4f) == 0xffffff && color_at(&p, 105, 185) == GREEN);
	finish(&p);

	v.form = WAVE_GRID;
	p = new_panel(0, 0);
	wave_view_show(&p, r, &v);
	CHECK(color_at(&p, 160.4f, 150) == 0xd43024);
	finish(&p);
}

static void test_back(void)
{
	const struct rect r = { 10, 100, 410, 200 };
	struct wave_view v = some(WAVE_DOWN, NULL, 0);
	struct panel p = new_panel(0, 0);

	// No line for the bar, as it gets a white one. The name of the moved end of the loop is at the base, here the top.
	v.loop_in = 9.5;
	v.loop_out = 12;
	v.edge = WAVE_LOOP_OUT;
	wave_view_back_show(&p, r, &v);
	CHECK(strcmp(s.written, "OUT|") == 0);
	CHECK(color_at(&p, 160.4f, 150) == 0x4c4c4c && color_at(&p, 210.5f, 150) == 0);
	CHECK(color_at(&p, 286, 102) == 0xff8205 && color_at(&p, 286, 198) == 0);
	finish(&p);
	v.loop_out = 0;
	v.beat_count = 0;
	p = new_panel(0, 0);
	wave_view_back_show(&p, r, &v);
	CHECK(s.written[0] == 0);
	mesh_free(&p.mesh);
}

static void test_names(void)
{
	const struct overview_phrase phrases[] = { { 6, 9, color_rgb(RED), "Intro", 5 }, { 9, 12, color_rgb(GREEN), "Up 1", 4 } };
	const struct rect r = { 10, 100, 410, 200 };
	struct wave_view v = some(WAVE_WHOLE, NULL, 0);
	struct panel p = new_panel(200, 150);

	v.phrases = phrases;
	v.phrase_count = 2;
	wave_view_show(&p, r, &v);
	CHECK(strcmp(s.written, "Up 1|1.1|") == 0);
	finish(&p);
	v.names = true;
	v.state = WAVE_LOADS;
	p = new_panel(0, 0);
	wave_view_show(&p, r, &v);
	CHECK(strcmp(s.written, "Loading…|Intro|Up 1|1.1|") == 0);
	finish(&p);
	v = (struct wave_view){ .form = WAVE_WHOLE, .state = WAVE_EMPTY, .middle = 210, .scale = 50 };
	p = new_panel(0, 0);
	wave_view_show(&p, r, &v);
	CHECK(s.written[0] == 0 && s.controls == 1);
	mesh_free(&p.mesh);
}

// However many there are, the parts do not run out.
static void test_many(void)
{
	const struct rect r = { 10, 100, 410, 200 };
	static struct overview_cue cues[300];
	static struct overview_phrase phrases[300];
	struct wave_view v = some(WAVE_WHOLE, cues, 300);
	struct panel p = new_panel(0, 0);

	for (size_t i = 0; i < 300; i++) {
		cues[i] = (struct overview_cue){ 7 + 0.02 * (double)i, 0, 'A', color_rgb(RED) };
		phrases[i] = (struct overview_phrase){ 7 + 0.02 * (double)i, 7.02 + 0.02 * (double)i, color_rgb(GREEN), "Up", 2 };
	}
	v.phrases = phrases;
	v.phrase_count = 300;
	v.names = true;
	wave_view_show(&p, r, &v);
	finish(&p);
}

static void test_cue_at(void)
{
	const struct overview_cue cues[] = { { 10, 0, 'A', color_rgb(RED) }, { 12, 0, 0, color_rgb(RED) }, { 10.1, 0, 'B', color_rgb(RED) } };
	const struct rect r = { 10, 100, 410, 200 }, lane = { 10, 10, 110, 410 };
	struct wave_view v = some(WAVE_WHOLE, cues, 3);

	// The nearer one of two.
	CHECK(wave_view_cue_at(r, &v, (struct point){ 211, 93 }) == 0 && wave_view_cue_at(r, &v, (struct point){ 216.5f, 93 }) == 2);
	CHECK(wave_view_cue_at(r, &v, (struct point){ 313, 195 }) == 1);
	CHECK(wave_view_cue_at(r, &v, (struct point){ 211, 150 }) == UINT32_MAX && wave_view_cue_at(r, &v, (struct point){ 211, 105 }) == UINT32_MAX);
	v.form = WAVE_DOWN;
	CHECK(wave_view_cue_at(r, &v, (struct point){ 211, 207 }) == 0 && wave_view_cue_at(r, &v, (struct point){ 313, 105 }) == 1);
	v.form = WAVE_UPRIGHT;
	CHECK(wave_view_cue_at(lane, &v, (struct point){ 15, 211 }) == 0 && wave_view_cue_at(lane, &v, (struct point){ 104, 313 }) == 1);
	CHECK(wave_view_cue_at(lane, &v, (struct point){ 60, 211 }) == UINT32_MAX);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_wave_view: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_forms();
	test_back();
	test_names();
	test_many();
	test_cue_at();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "wave view: all ok");
	return failures ? 1 : 0;
}
