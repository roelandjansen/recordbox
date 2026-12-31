#include <stdio.h>
#include <stdlib.h>

#include "../ui/logo.h"

static int failed;

#define CHECK(x) do { if (!(x)) { printf("%s:%d: %s\n", __FILE__, __LINE__, #x); failed = 1; } } while (0)

static const uint8_t *at(const uint8_t *rgba, int width, int x, int y)
{
	return rgba + 4 * (y * width + x);
}

int main(void)
{
	const struct color red = { 200, 0, 0, 255 };
	uint8_t *all = malloc(4 * 616 * 83);

	if (!all)
		return 1;
	CHECK(logo_draw(all, 616, 83, red));
	// The tile, the record on it, a letter, and what is inside of that.
	CHECK(at(all, 616, 11, 22)[3] == 255 && at(all, 616, 11, 22)[1] > 220);
	CHECK(at(all, 616, 24, 38)[1] < 60);
	CHECK(at(all, 616, 415, 40)[0] == 200 && at(all, 616, 415, 40)[1] == 0 && at(all, 616, 391, 44)[3] == 0);
	// Its colours never have more than their alpha.
	for (int i = 0; i < 616 * 83; i++)
		CHECK(all[4 * i] <= all[4 * i + 3] && all[4 * i + 1] <= all[4 * i + 3] && all[4 * i + 2] <= all[4 * i + 3]);
	for (int h = 1; h <= 83; h++)
		CHECK(logo_draw(all, h * 616 / 83, h, red));
	CHECK(logo_draw(all, 1, 1, red) && !logo_draw(all, 0, 5, red) && !logo_draw(all, 5, -1, red));
	free(all);
	if (!failed)
		printf("logo: all ok\n");
	return failed;
}
