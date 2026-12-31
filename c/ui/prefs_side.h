#pragma once

#include "fx_parts.h"
#include "panel.h"

//
// Preferences around its page: the pages at the left with the place to search over them, and the tabs over the page.
//

#define PREFS_PAGES 16
#define PREFS_TABS 16

// The signs of the pages.
enum prefs_sign {
	PREFS_VIEW,
	PREFS_ANALYSIS,
	PREFS_DJ_SYSTEM,
	PREFS_KEYBOARD,
	PREFS_AUDIO,
	PREFS_EXTENSIONS,
	PREFS_CONTROLLER,
	PREFS_ADVANCED,
	PREFS_PLAN,
	PREFS_CLOUD,
};

struct prefs_page {
	enum prefs_sign sign;
	struct fx_text name;
	struct fx_text why;		// it cannot be opened, for this reason
};

struct prefs_tab {
	struct fx_text name;
	struct fx_text why;
};

struct prefs_side {
	const struct prefs_page *pages;	// up to PREFS_PAGES
	uint32_t page_count;
	uint32_t page;			// the open one, or page_count
	const struct prefs_tab *tabs;	// up to PREFS_TABS; those without room are left out
	uint32_t tab_count;
	uint32_t tab;
};

// The numbers of their controls.
uint32_t prefs_page_control(uint32_t page);
uint32_t prefs_tab_control(uint32_t page, uint32_t tab);	// of this page, as another one has others

// Where what is searched for is typed, in r, where all of Preferences is.
struct rect prefs_search_place(struct rect r);

// Returns the control of the page or tab that was clicked, or 0.
uint32_t prefs_side_show(struct panel *p, struct rect r, const struct prefs_side *s);

void prefs_sign_draw(struct panel *p, struct point at, enum prefs_sign sign, struct color color, struct color back);
