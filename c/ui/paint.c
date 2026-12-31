#include "paint.h"

#include <float.h>
#include <math.h>

// Four quarters of 33 points at most.
#define NODES 136

// A point of an outline, and the direction out of the shape. That one is longer than 1 at a corner, so that the sides
// keep their distance.
struct node {
	struct point at;
	struct point out;
};

struct path {
	struct node nodes[NODES];
	uint32_t count;
};

enum side {
	INSIDE,
	MIDDLE,
	OUTSIDE,
};

//
// Points
//

static struct point add(struct point a, struct point b)
{
	return (struct point){ a.x + b.x, a.y + b.y };
}

static struct point sub(struct point a, struct point b)
{
	return (struct point){ a.x - b.x, a.y - b.y };
}

static struct point times(struct point a, float f)
{
	return (struct point){ f * a.x, f * a.y };
}

static struct point divided(struct point a, float f)
{
	return (struct point){ a.x / f, a.y / f };
}

static struct point turned(struct point a)
{
	return (struct point){ a.y, -a.x };
}

static float square(struct point a)
{
	return a.x * a.x + a.y * a.y;
}

static bool zero(struct point a)
{
	return a.x == 0 && a.y == 0;
}

// The direction at a right angle to the way from a to b, of length 1.
static struct point across(struct point a, struct point b)
{
	const struct point d = sub(b, a);
	const float length = hypotf(d.x, d.y);

	return turned(length <= 0 ? d : divided(d, length));
}

static float to_pixel(float v, float scale)
{
	return roundf(v * scale) / scale;
}

static float to_pixel_center(float v, float scale)
{
	return (roundf(v * scale - 0.5f) + 0.5f) / scale;
}

// Whether a line of this many pixels is best drawn around the middle of a pixel.
static bool odd(float pixels)
{
	const float v = pixels * 0.5f + 0.25f;

	return v - truncf(v) > 0.5f;
}

//
// Outlines
//

static void put(struct path *path, struct point at, struct point out)
{
	if (path->count < NODES)
		path->nodes[path->count++] = (struct node){ at, out };
}

// Points on a circle for each quarter, for a radius.
static uint32_t quarter(float radius)
{
	if (radius <= 2)
		return 2;
	if (radius <= 5)
		return 4;
	if (radius < 18)
		return 8;
	return radius < 50 ? 16 : 32;
}

static struct point on_circle(uint32_t i, uint32_t count)
{
	const double a = 6.283185307179586 * i / count;

	return (struct point){ (float)cos(a), (float)sin(a) };
}

static void close_loop(struct path *path, const struct point *points, uint32_t count)
{
	struct point before = across(points[count - 1], points[0]);

	path->count = 0;
	for (uint32_t i = 0; i < count; i++) {
		struct point after = across(points[i], points[i + 1 == count ? 0 : i + 1]);

		if (zero(before))
			before = after;
		else if (zero(after))
			after = before;

		const struct point middle = divided(add(before, after), 2);

		put(path, points[i], divided(middle, square(middle)));
		before = after;
	}
}

static void open_line(struct path *path, const struct point *points, uint32_t count)
{
	struct point before = across(points[0], points[1]);

	path->count = 0;
	put(path, points[0], before);
	for (uint32_t i = 1; i + 1 < count; i++) {
		struct point after = across(points[i], points[i + 1]);

		if (zero(before))
			before = after;
		else if (zero(after))
			after = before;

		const struct point middle = divided(add(before, after), 2);
		const float length = square(middle);

		if (length < 0.5f) {
			// Sharper than a right angle: the corner is cut off.
			const float l = hypotf(middle.x, middle.y);
			const struct point center = l <= 0 ? middle : divided(middle, l);
			const struct point a = divided(add(before, center), 2);
			const struct point b = divided(add(after, center), 2);

			put(path, points[i], divided(a, square(a)));
			put(path, points[i], divided(b, square(b)));
		} else {
			put(path, points[i], divided(middle, length));
		}
		before = after;
	}
	put(path, points[count - 1], across(points[count - 2], points[count - 1]));
}

// Clockwise, as seen on the screen, so that the directions point outwards.
static void clockwise(struct path *path)
{
	struct point before = path->nodes[path->count - 1].at;
	double area = 0;

	for (uint32_t i = 0; i < path->count; i++) {
		const struct point at = path->nodes[i].at;

		area += (double)(before.x * at.y - at.x * before.y);
		before = at;
	}
	if (area >= 0)
		return;
	for (uint32_t i = 0; i < path->count / 2; i++) {
		const struct node n = path->nodes[i];

		path->nodes[i] = path->nodes[path->count - 1 - i];
		path->nodes[path->count - 1 - i] = n;
	}
	for (uint32_t i = 0; i < path->count; i++)
		path->nodes[i].out = (struct point){ -path->nodes[i].out.x, -path->nodes[i].out.y };
}

//
// Triangles
//

static uint32_t corner(const struct paint *p, struct point at, struct color c)
{
	return mesh_vertex(p->mesh, at.x, at.y, c);
}

// Around it is an edge that fades out, `soft` wide.
static void fill_path(const struct paint *p, struct path *path, struct color fill, float soft)
{
	const uint32_t first = (uint32_t)p->mesh->vertex_count;
	const uint32_t n = path->count;
	uint32_t before = n - 1;

	if (color_same(fill, COLOR_NONE) || n < 3)
		return;
	clockwise(path);
	for (uint32_t i = 2; i < n; i++)
		mesh_triangle(p->mesh, first + 2 * (i - 1), first, first + 2 * i);
	for (uint32_t i = 0; i < n; i++) {
		const struct point d = times(path->nodes[i].out, 0.5f * soft);

		corner(p, sub(path->nodes[i].at, d), fill);
		corner(p, add(path->nodes[i].at, d), COLOR_NONE);
		mesh_triangle(p->mesh, first + 2 * i, first + 2 * before, first + 2 * before + 1);
		mesh_triangle(p->mesh, first + 2 * before + 1, first + 2 * i + 1, first + 2 * i);
		before = i;
	}
}

// Two triangles between each of the `lanes` + 1 vertices of two points of a line.
static void join(const struct paint *p, uint32_t first, uint32_t lanes, uint32_t from, uint32_t to)
{
	const uint32_t a = first + (lanes + 1) * from;
	const uint32_t b = first + (lanes + 1) * to;

	for (uint32_t i = 0; i < lanes; i++) {
		mesh_triangle(p->mesh, a + i, a + i + 1, b + i);
		mesh_triangle(p->mesh, a + i + 1, b + i, b + i + 1);
	}
}

// What is inside the line, which has as many vertices for each point.
static void fill_inside(const struct paint *p, uint32_t inner, uint32_t each, uint32_t n)
{
	for (uint32_t i = 2; i < n; i++)
		mesh_triangle(p->mesh, inner + each * (i - 1), inner, inner + each * i);
}

// A closed line can have a fill.
static void stroke_path(const struct paint *p, struct path *path, bool closed, enum side side, float width, struct color color, struct color fill)
{
	const float pixel = 1.0f / p->scale;
	const uint32_t first = (uint32_t)p->mesh->vertex_count;
	const uint32_t n = path->count;
	const bool filled = !color_same(fill, COLOR_NONE);

	if (n < 2 || width <= 0 || color_same(color, COLOR_NONE))
		return;
	if (filled)
		clockwise(path);
	if (side != MIDDLE) {
		const float move = side == INSIDE ? -0.5f * width : 0.5f * width;

		for (uint32_t i = 0; i < n; i++)
			path->nodes[i].at = add(path->nodes[i].at, times(path->nodes[i].out, move));
	}

	if (width <= 0.9f * pixel) {
		// Thinner than a pixel: a ridge of two pixels that is less strong, not thinner.
		// With a fill it is moved out, so that the fill keeps its size.
		const struct color weak = color_dim(color, width / pixel);
		const float move = filled ? 0.5f * (pixel - width) : 0;

		for (uint32_t i = 0; i < n; i++) {
			const struct point at = add(path->nodes[i].at, times(path->nodes[i].out, move));
			const struct point d = times(path->nodes[i].out, pixel);

			corner(p, add(at, d), COLOR_NONE);
			corner(p, at, weak);
			corner(p, sub(at, d), fill);
			if (closed || i > 0)
				join(p, first, 2, i > 0 ? i - 1 : n - 1, i);
		}
		if (filled)
			fill_inside(p, first + 2, 3, n);
		return;
	}

	const float inner = 0.5f * (width - pixel);
	const float outer = 0.5f * (width + pixel);

	for (uint32_t i = 0; i < n; i++) {
		const struct point at = path->nodes[i].at;
		const struct point out = path->nodes[i].out;
		struct point end = { 0, 0 };

		// The ends of an open line fade out as well.
		if (!closed && i == 0)
			end = times(turned(out), pixel);
		else if (!closed && i == n - 1)
			end = times((struct point){ -turned(out).x, -turned(out).y }, pixel);
		corner(p, add(add(at, times(out, outer)), end), COLOR_NONE);
		corner(p, add(at, times(out, inner)), color);
		corner(p, sub(at, times(out, inner)), color);
		corner(p, add(sub(at, times(out, outer)), end), fill);
		if (closed || i > 0)
			join(p, first, 3, i > 0 ? i - 1 : n - 1, i);
		if (!closed && (i == 0 || i == n - 1)) {
			mesh_triangle(p->mesh, first + 4 * i, first + 4 * i + 1, first + 4 * i + 2);
			mesh_triangle(p->mesh, first + 4 * i, first + 4 * i + 2, first + 4 * i + 3);
		}
	}
	if (filled)
		fill_inside(p, first + 3, 4, n);
}

//
// Shapes
//

// The line gets half a pixel more at each end, so it is made to start and end in the middle of one.
static void ends(float *a, float *b, float scale)
{
	const float quarter_pixel = *a < *b ? 0.25f * (1.0f / scale) : -0.25f * (1.0f / scale);

	*a = to_pixel_center(*a + quarter_pixel, scale);
	*b = to_pixel_center(*b - quarter_pixel, scale);
}

// A line that runs straight down or across, moved to whole pixels.
void paint_straight(const struct paint *p, struct point a, struct point b, float width, struct color color)
{
	const float pixel = 1.0f / p->scale;
	const bool centered = width <= pixel || odd(p->scale * width);
	struct path path = { .count = 0 };

	if (width <= 0 || color_same(color, COLOR_NONE))
		return;
	if (a.x == b.x) {
		a.x = centered ? to_pixel_center(a.x, p->scale) : to_pixel(a.x, p->scale);
		b.x = a.x;
		ends(&a.y, &b.y, p->scale);
	}
	if (a.y == b.y) {
		a.y = centered ? to_pixel_center(a.y, p->scale) : to_pixel(a.y, p->scale);
		b.y = a.y;
		ends(&a.x, &b.x, p->scale);
	}
	put(&path, a, across(a, b));
	put(&path, b, across(a, b));
	stroke_path(p, &path, false, MIDDLE, width, color, COLOR_NONE);
}

static void round_corner(struct point *points, uint32_t *count, struct point center, float radius, uint32_t which)
{
	const uint32_t steps = quarter(radius);

	if (radius <= 0) {
		points[(*count)++] = center;
		return;
	}
	for (uint32_t i = 0; i <= steps; i++)
		points[(*count)++] = add(center, times(on_circle(which * steps + i, 4 * steps), radius));
}

// Those at the sides `square` are not round.
static void rect_path(struct path *path, struct rect r, float radius, uint32_t square)
{
	const float w = r.x1 - r.x0;
	const float h = r.y1 - r.y0;
	const float eps = FLT_EPSILON * fmaxf(w, h);
	struct point points[NODES];
	uint32_t n = 0;

	radius = fmaxf(fminf(radius, fminf(w * 0.5f, h * 0.5f)), 0);
	if (radius == 0 || square == (PAINT_LEFT | PAINT_RIGHT)) {
		points[n++] = (struct point){ r.x0, r.y0 };
		points[n++] = (struct point){ r.x1, r.y0 };
		points[n++] = (struct point){ r.x1, r.y1 };
		points[n++] = (struct point){ r.x0, r.y1 };
	} else {
		const float left = square & PAINT_LEFT ? 0 : radius, right = square & PAINT_RIGHT ? 0 : radius;

		// Where two corners meet without a side between them, their common point counts once.
		round_corner(points, &n, (struct point){ r.x1 - right, r.y1 - right }, right, 0);
		n -= w <= left + right + eps;
		round_corner(points, &n, (struct point){ r.x0 + left, r.y1 - left }, left, 1);
		n -= h <= left + left + eps;
		round_corner(points, &n, (struct point){ r.x0 + left, r.y0 + left }, left, 2);
		n -= w <= left + right + eps;
		round_corner(points, &n, (struct point){ r.x1 - right, r.y0 + right }, right, 3);
		n -= h <= right + right + eps;
	}
	close_loop(path, points, n);
}

// A line is always drawn inside of r, so for one on the edge r is made larger first.
static void draw_rect(const struct paint *p, struct rect r, float radius, uint32_t square, struct color fill, float width, enum side side, struct color line)
{
	const float pixel = 1.0f / p->scale;
	const float grow = side == MIDDLE ? width / 2.0f : 0;
	struct path path;

	if (width > 0 && !color_same(line, COLOR_NONE)) {
		const struct rect all = { r.x0 - grow, r.y0 - grow, r.x1 + grow, r.y1 + grow };

		if (fminf(all.x1 - all.x0, all.y1 - all.y0) <= 2.0f * width + 0.5f * pixel) {
			// The line covers all.
			draw_rect(p, all, radius, square, line, 0, side, COLOR_NONE);
			return;
		}
	} else {
		const struct point center = { (r.x0 + r.x1) / 2.0f, (r.y0 + r.y1) / 2.0f };

		if (r.x1 - r.x0 <= 2.0f * pixel) {
			paint_straight(p, (struct point){ center.x, r.y0 }, (struct point){ center.x, r.y1 }, r.x1 - r.x0, fill);
			return;
		}
		if (r.y1 - r.y0 <= 2.0f * pixel) {
			paint_straight(p, (struct point){ r.x0, center.y }, (struct point){ r.x1, center.y }, r.y1 - r.y0, fill);
			return;
		}
	}

	if (side == MIDDLE && width > 0 && (width <= pixel || odd(p->scale * width)))
		r = (struct rect){ to_pixel_center(r.x0, p->scale), to_pixel_center(r.y0, p->scale), to_pixel_center(r.x1, p->scale),
			to_pixel_center(r.y1, p->scale) };
	else
		r = (struct rect){ to_pixel(r.x0, p->scale), to_pixel(r.y0, p->scale), to_pixel(r.x1, p->scale), to_pixel(r.y1, p->scale) };
	r = (struct rect){ r.x0 - grow, r.y0 - grow, r.x1 + grow, r.y1 + grow };
	if (radius != 0)
		radius = fmaxf(radius + grow + 0.4f, width + 0.1f);

	rect_path(&path, r, radius, square);
	if (width > 0 && !color_same(line, COLOR_NONE))
		stroke_path(p, &path, true, INSIDE, width, line, fill);
	else
		fill_path(p, &path, fill, 1.0f / p->scale);
}

void paint_rect(const struct paint *p, struct rect r, float radius, struct color fill)
{
	draw_rect(p, r, roundf(radius), 0, fill, 0, MIDDLE, COLOR_NONE);
}

void paint_box(const struct paint *p, struct rect r, float radius, struct color fill, float width, struct color edge)
{
	draw_rect(p, r, roundf(radius), 0, fill, width, INSIDE, width > 0 ? edge : COLOR_NONE);
}

void paint_shadow(const struct paint *p, struct rect r, float radius, float blur, struct color color)
{
	const float pixel = 1.0f / p->scale;
	struct path path;

	r = (struct rect){ to_pixel(r.x0, p->scale), to_pixel(r.y0, p->scale), to_pixel(r.x1, p->scale), to_pixel(r.y1, p->scale) };
	blur = fmaxf(fminf(blur, fminf(r.x1 - r.x0, r.y1 - r.y0) - 0.1f), 0);
	rect_path(&path, r, roundf(radius) + 0.5f * blur + 0.4f, 0);
	fill_path(p, &path, color, fmaxf(blur, pixel));
}

void paint_outline(const struct paint *p, struct rect r, float radius, float width, struct color color)
{
	if (width > 0 && !color_same(color, COLOR_NONE))
		draw_rect(p, r, roundf(radius), 0, COLOR_NONE, width, MIDDLE, color);
}

void paint_joined(const struct paint *p, struct rect r, float radius, uint32_t square, struct color fill, float width, struct color edge)
{
	draw_rect(p, r, roundf(radius), square, fill, 0, MIDDLE, COLOR_NONE);
	if (width > 0 && !color_same(edge, COLOR_NONE))
		draw_rect(p, r, roundf(radius), square, COLOR_NONE, width, MIDDLE, edge);
}

void paint_outline_inside(const struct paint *p, struct rect r, float radius, float width, struct color color)
{
	if (width > 0 && !color_same(color, COLOR_NONE))
		draw_rect(p, r, roundf(radius), 0, COLOR_NONE, width, INSIDE, color);
}

void paint_disc(const struct paint *p, struct point center, float radius, struct color fill, float width, struct color edge)
{
	const uint32_t steps = 4 * quarter(radius);
	struct path path = { .count = 0 };

	if (radius <= 0)
		return;
	// The first point is there twice, as in epaint.
	for (uint32_t i = 0; i <= steps; i++) {
		const struct point out = on_circle(i, steps);

		put(&path, add(center, times(out, radius)), out);
	}
	if (width > 0 && !color_same(edge, COLOR_NONE))
		stroke_path(p, &path, true, OUTSIDE, width, edge, fill);
	else
		fill_path(p, &path, fill, 1.0f / p->scale);
}

void paint_circle(const struct paint *p, struct point center, float radius, struct color fill)
{
	paint_disc(p, center, radius, fill, 0, COLOR_NONE);
}

void paint_polygon(const struct paint *p, const struct point *points, size_t count, struct color fill)
{
	struct path path;

	if (count < 3 || count > PAINT_POINTS)
		return;
	close_loop(&path, points, (uint32_t)count);
	fill_path(p, &path, fill, 1.0f / p->scale);
}

void paint_ellipse(const struct paint *p, struct point center, struct point radius, struct color fill)
{
	const uint32_t steps = 8;	// of each quarter
	const float ratio = fmaxf(0, fminf(1, radius.y / radius.x / 2));
	struct point points[PAINT_POINTS];

	if (!(radius.x > 0) || !(radius.y > 0))
		return;
	for (uint32_t i = 0; i < steps; i++) {
		// More of them where it bends the most.
		const float part = (float)i / (float)steps;
		const float angle = (2 * (part - part * part) * ratio + part * part) * (3.14159265358979f / 2);
		const float x = i ? radius.x * cosf(angle) : radius.x;
		const float y = i ? radius.y * sinf(angle) : 0;

		points[i] = (struct point){ center.x + x, center.y + y };
		points[2 * steps + i] = (struct point){ center.x - x, center.y - y };
		points[2 * steps - i] = (struct point){ center.x - x, center.y + y };
		points[(4 * steps - i) % (4 * steps)] = (struct point){ center.x + x, center.y - y };
	}
	points[steps] = (struct point){ center.x, center.y + radius.y };
	points[3 * steps] = (struct point){ center.x, center.y - radius.y };
	paint_polygon(p, points, 4 * steps, fill);
}

void paint_line(const struct paint *p, const struct point *points, size_t count, float width, struct color color)
{
	struct path path;

	if (count < 2 || count > PAINT_POINTS)
		return;
	open_line(&path, points, (uint32_t)count);
	stroke_path(p, &path, false, MIDDLE, width, color, COLOR_NONE);
}

void paint_loop(const struct paint *p, const struct point *points, size_t count, float width, struct color color)
{
	struct path path;

	if (count < 3 || count > PAINT_POINTS)
		return;
	close_loop(&path, points, (uint32_t)count);
	stroke_path(p, &path, true, MIDDLE, width, color, COLOR_NONE);
}

void paint_gradient(const struct paint *p, struct rect r, struct color top, struct color bottom)
{
	const uint32_t first = mesh_vertex(p->mesh, r.x0, r.y0, top);

	mesh_vertex(p->mesh, r.x1, r.y0, top);
	mesh_vertex(p->mesh, r.x1, r.y1, bottom);
	mesh_vertex(p->mesh, r.x0, r.y1, bottom);
	mesh_triangle(p->mesh, first, first + 1, first + 2);
	mesh_triangle(p->mesh, first, first + 2, first + 3);
}

// The triangles from `first` on show the picture that fills r.
static void show_picture(const struct paint *p, size_t first, struct rect r)
{
	for (size_t i = first; i < p->mesh->vertex_count; i++) {
		struct vertex *v = &p->mesh->vertices[i];

		v->u = (v->x - r.x0) / (r.x1 - r.x0);
		v->v = (v->y - r.y0) / (r.y1 - r.y0);
	}
}

void paint_picture(const struct paint *p, struct rect r, struct color tint)
{
	const size_t first = p->mesh->vertex_count;

	r = (struct rect){ to_pixel(r.x0, p->scale), to_pixel(r.y0, p->scale), to_pixel(r.x1, p->scale), to_pixel(r.y1, p->scale) };
	if (r.x1 <= r.x0 || r.y1 <= r.y0)
		return;
	paint_rect(p, r, 0, tint);
	show_picture(p, first, r);
}

void paint_photo_part(const struct paint *p, struct rect r, struct rect whole, struct color tint)
{
	const size_t first = p->mesh->vertex_count;

	if (r.x1 <= r.x0 || r.y1 <= r.y0)
		return;
	paint_gradient(p, r, tint, tint);
	show_picture(p, first, whole);
}

void paint_photo(const struct paint *p, struct rect r, struct color tint)
{
	paint_photo_part(p, r, r, tint);
}
