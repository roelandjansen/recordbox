// EDIT mode. Its argument is a font.

#include <math.h>
#include <string.h>

#include "../ui/edit_wave.h"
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

// The tip of a tab with its soft edge is a little further out.
#define OUT(r) ((struct rect){ (r).x0 - 1, (r).y0 - 1, (r).x1 + 1, (r).y1 + 1 })

static const uint32_t NONE[EDIT_PICTURES];
static const struct edit_look LOOK = { NONE, true };

static void test_bar(void)
{
	const struct rect r = { 2, 2, 1510, 32 };
	struct edit_bar b = { .look = LOOK, .name = T("New Project"), .quantize = T("AUTO") };
	struct panel p = new_panel(100, 15);

	edit_bar_show(&p, r, &b);
	CHECK(strcmp(s.written, "New Project|Q|:|AUTO|") == 0 && s.controls == 5 && strncmp(s.tip, "Quantize:", 9) == 0);
	CHECK(color_at(&p, 836, 11.8f) == 0x969696);
	check_panel(&p, OUT(r), PANEL_LETTERS);

	// Its loop sign is in its colour, and there is a pause in place of the triangle.
	b.loops = b.loaded = b.playing = true;
	p = new_panel(0, 0);
	edit_bar_show(&p, r, &b);
	CHECK(color_at(&p, 836, 12.8f) == 0xff8205 && color_at(&p, 768, 17) == 0x969696 && color_at(&p, 773, 17) == 0x191919);
	check_panel(&p, OUT(r), PANEL_LETTERS);
}

static void test_track(void)
{
	const struct rect r = { 2, 34, 1186, 260 };
	struct edit_track t = { .look = LOOK, .title = T("Night Drive"), .about = T("Track Title: Night Drive"), .key = T("Am"), .bpm = T("124.00"), .length = 48870 };
	struct panel p = new_panel(0, 0);
	struct edit_places places;

	t.length = 0;
	edit_track_show(&p, r, &t);
	CHECK(strcmp(s.written, "Not Loaded.|00:00|.0|") == 0 && s.controls == 0);
	check_panel(&p, OUT(r), PANEL_LETTERS);

	t.state = EDIT_LOADED;
	t.length = 3648870;
	p = new_panel(0, 0);
	places = edit_track_show(&p, r, &t);
	CHECK(strcmp(s.written, "Night Drive|60:48|.8|Am|124.00|") == 0 && s.controls == 2 && strcmp(s.tip, "Track Title: Night Drive") == 0);
	CHECK(places.whole.x0 == 82 && places.whole.y0 == 64 && places.whole.y1 == 111 && places.wave.y0 == 117 && places.wave.y1 == 252);
	check_panel(&p, OUT(r), PANEL_LETTERS);
}

static void test_pads(void)
{
	const struct rect r = { 2, 600, 1484, 809 };
	struct edit_pads e = { .look = LOOK, .enabled = 0xff };
	struct panel p = new_panel(0, 0);

	edit_pads_show(&p, r, &e);
	CHECK(strcmp(s.written, "SELECT|BEAT SELECT|EDIT|1 BEAT|2 BEAT|4 BEAT|8 BEAT|16 BEAT|32 BEAT|64 BEAT|128 BEAT|CLONE|COPY|PASTE|INSERT|DELETE|CLEAR|UNDO|REDO|") == 0);
	CHECK(s.controls == 19);
	check_panel(&p, OUT(r), PANEL_LETTERS);

	e.lengths = true;
	p = new_panel(0, 0);
	edit_pads_show(&p, r, &e);
	CHECK(strncmp(s.written, "BEAT SELECT|SELECT|EDIT|HALF|DOUBLE|CANCEL|CLONE|", 49) == 0 && s.controls == 14);
	check_panel(&p, OUT(r), PANEL_LETTERS);
}

static void test_palette(void)
{
	const struct rect r = { 1190, 34, 1510, 292 }, row = { 1216, 70, 1504, 150 };
	struct edit_tools t = { .look = LOOK, .arrow = 100 };
	struct edit_clip c = { .look = LOOK, .name = T("4.0 Bars"), .length = 16, .playing = true, .at = 8, .deletes = true };
	struct panel p = new_panel(0, 0);
	struct rect at;

	edit_tools_show(&p, r, &t);
	CHECK(strcmp(s.written, "<|") == 0 && s.controls == 1);
	check_panel(&p, OUT(r), PANEL_LETTERS);
	t.open = t.filled = t.takes = true;
	p = new_panel(0, 0);
	at = edit_tools_show(&p, r, &t);
	CHECK(strcmp(s.written, ">|PALETTE|") == 0 && s.controls == 3 && at.x0 == 1214 && at.y0 == 68 && at.x1 == 1506);
	CHECK(color_at(&p, 1214.4f, 200) == 0xffffff);
	check_panel(&p, OUT(r), PANEL_LETTERS);

	p = new_panel(0, 0);
	at = edit_clip_back_show(&p, row, &c);
	CHECK(at.x0 == 1218 && at.y0 == 72 && at.x1 == 1502 && at.y1 == 120 && color_at(&p, 1218 + 71.4f, 100) == 0 && color_at(&p, 1225, 100) == 0x323232);
	check_panel(&p, row, PANEL_COLORS);
	p = new_panel(0, 0);
	edit_clip_show(&p, row, &c);
	CHECK(strcmp(s.written, "4.0 Bars|") == 0 && s.controls == 5 && color_at(&p, 1360, 100) == 0xffffff);
	check_panel(&p, row, PANEL_LETTERS);
	c.named = true;
	p = new_panel(0, 0);
	edit_clip_show(&p, row, &c);
	CHECK(s.written[0] == 0 && s.controls == 5);
	check_panel(&p, row, PANEL_LETTERS);

	p = new_panel(0, 0);
	edit_add_show(&p, row, true, true);
	CHECK(s.controls == 1 && strncmp(s.tip, "Add to palette:", 15) == 0);
	check_panel(&p, row, PANEL_COLORS);
}

static void test_rest(void)
{
	const struct rect r = { 2, 800, 742, 830 };
	struct panel p = new_panel(100, 825);

	// Below the end there is no control, though it can be seen.
	edit_browser_show(&p, r, 820, false, true);
	CHECK(strcmp(s.written, "BROWSER|") == 0 && s.controls == 1);
	check_panel(&p, OUT(r), PANEL_LETTERS);

	p = new_panel(0, 0);
	edit_note_show(&p, (struct point){ 495, 50 }, 500, false, (struct fx_text)T("00:12.3   7.1"));
	CHECK(s.ends <= 496.1f && s.controls == 0);
	mesh_free(&p.mesh);
}

static void test_whole(void)
{
	const struct rect r = { 82, 64, 1186, 111 };
	struct edit_whole w = { .length = 104, .play = 52, .shows = { 10, 40 }, .chosen = { EDIT_RANGE, { 60, 70 } } };
	struct panel p = new_panel(0, 0);

	edit_whole_back_show(&p, r, &w);
	CHECK(color_at(&p, 82 + 340, 80) == 0x191919 && color_at(&p, 500, 80) == 0x4b4b4b);
	check_panel(&p, r, PANEL_COLORS);
	p = new_panel(0, 0);
	edit_whole_show(&p, r, &w);
	CHECK(color_at(&p, 634.3f, 81) == 0x007de1 && color_at(&p, 719.1f, 81) == 0x007de1 && color_at(&p, 825.4f, 81) == 0x007de1 && s.controls == 1);
	CHECK(color_at(&p, 300, 64.3f) == 0x007de1 && color_at(&p, 300, 80) == 0);
	check_panel(&p, r, PANEL_COLORS);
}

#define RED 0xc81e5a
#define GREEN 0x28e214

static void test_wave(void)
{
	const struct overview_cue cues[] = { { 1, 0, 'A', color_rgb(RED) }, { -30, 6, 'B', color_rgb(GREEN) }, { 9, 0, 0, color_rgb(0xff0000) } };
	const struct edit_range silent = { 12, 14 };
	const struct rect r = { 0, 100, 400, 300 };
	struct edit_wave w = { .length = 30, .play = 3, .scale = 20, .bar = 1, .bpm = 127.999, .chosen = { EDIT_RANGE, { 8, 12 } },
		.silent = &silent, .silent_count = 1, .cues = cues, .cue_count = 3 };
	struct panel p = new_panel(0, 0);
	struct rect at = edit_wave_back_show(&p, r, &w);

	// The first beat is before the first whole bar.
	CHECK(strncmp(s.written, "2.1|3.1|", 8) == 0 && at.y0 == 116 && at.y1 == 300);
	CHECK(color_at(&p, 100.4f, 201) == 0x4b4b4b && color_at(&p, 120.6f, 201) == 0x323232 && color_at(&p, 110.2f, 201) == 0x191919);
	finish(&p);

	p = new_panel(0, 0);
	edit_wave_show(&p, r, &w);
	CHECK(strncmp(s.written, "A|B|1.0 Bars|", 13) == 0 && strstr(s.written, "4 Beats|") && strstr(s.written, "00:01|") && strstr(s.written, "128.|00|"));
	// A loop that began before what shows is there too, half clear.

	CHECK(color_at(&p, 60.2f, 201) == 0xffffff && color_at(&p, 20.2f, 201) == RED && color_at(&p, 160.2f, 201) == 0x40a0ff);
	finish(&p);

	w.chosen.kind = EDIT_POINT;
	w.from = -1000;
	w.length = 100000;
	w.scale = 0.1;
	w.drops = true;
	p = new_panel(0, 0);
	edit_wave_back_show(&p, r, &w);
	finish(&p);
	p = new_panel(0, 0);
	edit_wave_show(&p, r, &w);
	finish(&p);
}

static void test_many(void)
{
	static struct overview_cue cues[300];
	const struct rect r = { 0, 100, 400, 300 };
	const struct edit_wave w = { .length = 400, .scale = 1, .bpm = 120, .cues = cues, .cue_count = 300 };
	struct panel p = new_panel(0, 0);

	for (size_t i = 0; i < 300; i++)
		cues[i] = (struct overview_cue){ (double)i, 0, 'A', color_rgb(RED) };
	edit_wave_show(&p, r, &w);
	finish(&p);
}

static void test_zoom(void)
{
	const struct rect r = { 2, 214, 118, 244 };
	struct edit_zoom z = { .look = LOOK, .open = true, .closer = true };
	struct panel p = new_panel(0, 0);

	edit_zoom_show(&p, r, &z);
	CHECK(strcmp(s.written, "RST|") == 0 && s.controls == 4 && strcmp(s.tip, "Zoom Out") == 0);
	check_panel(&p, OUT(r), PANEL_LETTERS);
	z.open = false;
	p = new_panel(0, 0);
	edit_zoom_show(&p, r, &z);
	CHECK(s.controls == 1 && s.written[0] == 0);
	check_panel(&p, r, PANEL_COLORS);
}

int main(int argc, char **argv)
{
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;

	text = text_new();
	if (!text || !data) {
		printf("test_edit: which font?\n");
		return 1;
	}
	family = text_add_family(text, &(struct text_face){ .data = data, .scale = 1 }, 1);
	test_bar();
	test_track();
	test_pads();
	test_palette();
	test_rest();
	test_whole();
	test_wave();
	test_many();
	test_zoom();
	text_free(text);
	free(data);
	printf("%s\n", failures ? "FAILED" : "edit: all ok");
	return failures ? 1 : 0;
}
