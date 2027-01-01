#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "layers.h"
#include "mesh.h"
#include "paint.h"

//
// Everything that one window shows in a picture: triangles, in the order in which they are drawn, for each of its layers.
// How things that cannot be used are made paler is as in egui 0.31, see app/THIRD-PARTY-NOTICES.md.
//

struct scene_shape {
	struct rect clip;		// nothing outside of it shows; in points
	uint64_t picture;		// 0: none
	const struct vertex *vertices;
	size_t vertex_count;
	const uint32_t *indices;
	size_t index_count;
};

struct scene_look {
	struct color toward;		// mixed half with this colour; COLOR_NONE: as it is
	float opacity;			// 0 to 1
};

// The number of a shape that was not added, as there was no memory.
#define SCENE_NONE SIZE_MAX

struct scene;

struct scene *scene_new(void);
void scene_free(struct scene *s);

// A new picture, with nothing in it.
void scene_clear(struct scene *s);

// In front of what the layer already has. Copies the triangles, and returns the number of the shape in this layer. Without
// triangles it only keeps a place, for scene_set.
size_t scene_add(struct scene *s, struct layer layer, const struct scene_shape *shape, struct scene_look look);

// Puts this in the place of shape n of the layer.
void scene_set(struct scene *s, struct layer layer, size_t n, const struct scene_shape *shape, struct scene_look look);

// Calls `show` for each shape that has triangles, from back to front. `order` has the layers in their order; those of the same
// kind that are not in it come after them. What `show` gets is only there until it returns.
void scene_show(const struct scene *s, const struct layer *order, size_t count, void (*show)(void *to, const struct scene_shape *shape),
	void *to);
