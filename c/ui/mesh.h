#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

//
// Triangles, as the graphics card draws them. A vertex is as egui's, so that egui can draw them too.
//

// The colours are multiplied by the alpha.
struct color {
	uint8_t r;
	uint8_t g;
	uint8_t b;
	uint8_t a;
};

struct vertex {
	float x;			// in points
	float y;
	float u;			// 0 to 1; at 0, 0 the picture is white
	float v;
	struct color color;
};

// A zeroed struct is empty.
struct mesh {
	struct vertex *vertices;
	uint32_t *indices;		// three for each triangle
	size_t vertex_count;
	size_t index_count;
	size_t vertex_room;
	size_t index_room;
	bool failed;			// there was no memory for all of it
};

// Both return the number of the vertex.
uint32_t mesh_vertex(struct mesh *m, float x, float y, struct color c);
// One that shows a place of a picture, in this color.
uint32_t mesh_picture_vertex(struct mesh *m, float x, float y, float u, float v, struct color c);
void mesh_triangle(struct mesh *m, uint32_t a, uint32_t b, uint32_t c);

// Empties it, but keeps its memory.
void mesh_clear(struct mesh *m);
void mesh_free(struct mesh *m);
