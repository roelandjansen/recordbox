// The titles of the menus: their places, and that the program is asked for each one. Its argument is a font.

#include <string.h>

#include "../ui/menubar.h"
#include "fake_panel.h"

int main(int argc, char **argv)
{
	static const struct menubar_title titles[] = { { "File", 4 }, { "Edit", 4 }, { "Playlist", 8 } };
	static const struct panel_use lit = { .hovered = true, .hover = 1, .active = 0.5f };
	uint8_t *data = argc > 1 ? read_file(argv[1]) : NULL;
	struct text *t = text_new();
	const struct rect r = { 0, 0, 1512, 22 };
	struct seen s = { .click = { 20, 9 }, .use = &lit };
	size_t vertices[2];

	if (!t || !data) {
		printf("test_menubar: which font?\n");
		return 1;
	}
	const int family = text_add_family(t, &(struct text_face){ .data = data, .scale = 1 }, 1);

	// The first one is under the mouse, and then none is.
	for (int i = 0; i < 2; i++) {
		struct panel p = { .text = t, .scale = 1.5f, .families = { family, family }, .host = { &s, react, tip, ease, mouse_in, wrote, glide, slide } };

		for (uint32_t n = 0; n < 3; n++)
			menubar_show(&p, r, titles, n);
		CHECK(strcmp(s.written, "File|Edit|Playlist|") == 0 && s.controls == 3 && s.ends > 100 && s.ends < 200);
		vertices[i] = p.mesh.vertex_count;
		// One that is lit grows a point.
		check_panel(&p, (struct rect){ 0, -1, 1512, 22 }, PANEL_LETTERS);
		s = (struct seen){ .click = { 5, 9 }, .use = &lit };
	}
	CHECK(vertices[0] > vertices[1]);
	text_free(t);
	free(data);
	printf("%s\n", failures ? "FAILED" : "menubar: all ok");
	return failures ? 1 : 0;
}
