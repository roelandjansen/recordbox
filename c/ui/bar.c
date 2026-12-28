#include "bar.h"

#include <math.h>

#define TURN 6.283185307179586
#define POINTS 20

void bar_draw(const struct paint *p, struct rect r, float done, struct color back, struct color fill)
{
	const float half = (r.y1 - r.y0) / 2;
	const float radius = roundf(half);
	const float width = fmaxf((r.x1 - r.x0) * done, 2 * fminf(radius, half));

	paint_rect(p, r, radius, back);
	paint_rect(p, (struct rect){ r.x0, r.y0, r.x0 + width, r.y1 }, radius, fill);
}

void bar_wait(const struct paint *p, struct rect r, double time, struct color color)
{
	const struct point center = { (r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2 };
	const float radius = (r.y1 - r.y0) / 2 - 2;
	const double start = time * TURN;
	const double end = start + TURN * 2 / 3 * sin(time);
	struct point points[POINTS];

	for (int i = 0; i < POINTS; i++) {
		const double t = (double)i / POINTS;
		const double angle = (1 - t) * start + t * end;

		points[i] = (struct point){ center.x + radius * (float)cos(angle), center.y + radius * (float)sin(angle) };
	}
	paint_line(p, points, POINTS, 3, color);
}
