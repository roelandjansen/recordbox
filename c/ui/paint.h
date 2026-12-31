#pragma once

#include "color.h"
#include "mesh.h"

//
// Shapes as triangles, with soft edges of one pixel. The method, and so the picture, is that of
// epaint 0.31, the drawing part of egui, see app/THIRD-PARTY-NOTICES.md.
//

struct point {
	float x;
	float y;
};

struct rect {
	float x0;
	float y0;
	float x1;
	float y1;
};

struct paint {
	struct mesh *mesh;		// shapes are added to it
	float scale;			// pixels per point; above 0
};

// The most points of a polygon or line.
#define PAINT_POINTS 48

// Its edges are moved to whole pixels. `radius` of the corners is rounded to whole points.
void paint_rect(const struct paint *p, struct rect r, float radius, struct color fill);

// Only the outline, half of it on each side of the edge.
void paint_outline(const struct paint *p, struct rect r, float radius, float width, struct color color);

// The same, but all of it inside.
void paint_outline_inside(const struct paint *p, struct rect r, float radius, float width, struct color color);

// Both, with the outline inside.
void paint_box(const struct paint *p, struct rect r, float radius, struct color fill, float width, struct color edge);

// Filled, with its outline as paint_outline draws it, for a button that touches its neighbours: its corners are not round at
// the sides in `square`.
#define PAINT_LEFT 1u
#define PAINT_RIGHT 2u

void paint_joined(const struct paint *p, struct rect r, float radius, uint32_t square, struct color fill, float width, struct color edge);

// Of something that lies over the rest: it fades out over `blur` points, half of them outside of r.
void paint_shadow(const struct paint *p, struct rect r, float radius, float blur, struct color color);

void paint_circle(const struct paint *p, struct point center, float radius, struct color fill);

// With an edge around it, outside of `radius`.
void paint_disc(const struct paint *p, struct point center, float radius, struct color fill, float width, struct color edge);

// For small ones: epaint uses more points for one that is more than some 140 pixels wide.
void paint_ellipse(const struct paint *p, struct point center, struct point radius, struct color fill);

// Without bends inwards.
void paint_polygon(const struct paint *p, const struct point *points, size_t count, struct color fill);

// An open line through at least two points.
void paint_line(const struct paint *p, const struct point *points, size_t count, float width, struct color color);

// The same through at least three, and back to the first.
void paint_loop(const struct paint *p, const struct point *points, size_t count, float width, struct color color);

// One straight line, moved to whole pixels if it goes across or down.
void paint_straight(const struct paint *p, struct point a, struct point b, float width, struct color color);

// From one colour at the top to another at the bottom. Its edges are hard, and not moved.
void paint_gradient(const struct paint *p, struct rect r, struct color top, struct color bottom);

// A whole picture, which the triangles then show; its edges are moved to whole pixels.
void paint_picture(const struct paint *p, struct rect r, struct color tint);

// The same for a photo: its edges are hard, and not moved.
void paint_photo(const struct paint *p, struct rect r, struct color tint);

// Only the part of it that is in r, if all of it is at `whole`.
void paint_photo_part(const struct paint *p, struct rect r, struct rect whole, struct color tint);
