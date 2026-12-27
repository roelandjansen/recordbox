#include "mesh.h"

#include <stdlib.h>

static bool make_room(void **list, size_t *room, size_t need, size_t size)
{
	size_t more = *room ? *room : 256;
	void *p;

	if (need <= *room)
		return true;
	while (more < need)
		more *= 2;
	p = realloc(*list, more * size);
	if (!p)
		return false;
	*list = p;
	*room = more;
	return true;
}

uint32_t mesh_picture_vertex(struct mesh *m, float x, float y, float u, float v, struct color c)
{
	if (m->failed || !make_room((void **)&m->vertices, &m->vertex_room, m->vertex_count + 1, sizeof(*m->vertices))) {
		m->failed = true;
		return 0;
	}
	m->vertices[m->vertex_count] = (struct vertex){ x, y, u, v, c };
	return (uint32_t)m->vertex_count++;
}

uint32_t mesh_vertex(struct mesh *m, float x, float y, struct color c)
{
	return mesh_picture_vertex(m, x, y, 0, 0, c);
}

void mesh_triangle(struct mesh *m, uint32_t a, uint32_t b, uint32_t c)
{
	if (m->failed || !make_room((void **)&m->indices, &m->index_room, m->index_count + 3, sizeof(*m->indices))) {
		m->failed = true;
		return;
	}
	m->indices[m->index_count++] = a;
	m->indices[m->index_count++] = b;
	m->indices[m->index_count++] = c;
}

void mesh_clear(struct mesh *m)
{
	m->vertex_count = 0;
	m->index_count = 0;
	m->failed = false;
}

void mesh_free(struct mesh *m)
{
	free(m->vertices);
	free(m->indices);
	*m = (struct mesh){ 0 };
}
