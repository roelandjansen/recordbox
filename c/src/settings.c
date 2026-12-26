#include "settings.h"

#include <string.h>

#include "bytes.h"

// Header: its length (96), three names of 32 bytes, the number of values. A checksum follows
// the values.
#define NAMES 96
#define NAME 32
#define HEADER 104
#define CHECKSUM 4

struct layout {
	const char *file;
	const char *vendor;
	const char *version;
	size_t len;
	bool checks_header;		// the checksum is over the header as well
	uint8_t defaults[SETTINGS_MAX];

	//
	// Offsets of the settings that are known, as pairs of first and last; 0, 0 after them
	//
	uint8_t known[16];
};

static const struct layout layouts[SETTINGS_FILES] = {
	[SETTINGS_MY] = {
		"MYSETTING.DAT", "PIONEER", "0.001", 40, false,
		{ 0x78, 0x56, 0x34, 0x12, 2, 0, 0, 0, 0x81, 0x83, 0x81, 0x88, 0x81, 1, 0x82, 0x81, 0x81, 1, 1, 1, 0x82, 0x80, 0x80, 0x81, 0x80, 0x81, 0x80, 0, 0, 0x81, 0, 0, 0x81, 0x81, 0x81, 0x80, 0x81, 0x80 },
		{ 8, 12, 14, 16, 20, 26, 29, 29, 32, 37 },
	},
	[SETTINGS_MY2] = {
		"MYSETTING2.DAT", "PIONEER", "0.001", 40, false,
		{ 0x81, 0x80, 0x83, 0x83, 0x81, 0x80, 0x80, 0, 0, 0, 0x80, 0x81, 0x85 },
		{ 0, 4, 10, 10, 12, 12 },
	},
	[SETTINGS_DEVICE] = {
		"DEVSETTING.DAT", "PIONEER DJ", "7.2.19", 32, false,
		{ 0x78, 0x56, 0x34, 0x12, 1, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1 },
		{ 9, 10, 13, 13 },
	},
	[SETTINGS_MIXER] = {
		"DJMMYSETTING.DAT", "PioneerDJ", "1.000", 52, true,
		{ 0x78, 0x56, 0x34, 0x12, 1, 0, 0, 0, 0x20, 0, 0, 0, 0x81, 0x82, 0x80, 0x80, 0x81, 0x81, 0x80, 0x81, 0x80, 0x80, 0x85, 0x82, 0x80 },
		{ 12, 24 },
	},
};

// CRC-16/XMODEM
static uint16_t checksum(const uint8_t *data, size_t len)
{
	uint16_t crc = 0;

	for (size_t i = 0; i < len; i++) {
		crc = (uint16_t)(crc ^ data[i] << 8);
		for (int bit = 0; bit < 8; bit++)
			crc = (uint16_t)(crc & 0x8000 ? crc << 1 ^ 0x1021 : crc << 1);
	}
	return crc;
}

static uint16_t file_checksum(const struct layout *l, const uint8_t *data)
{
	return l->checks_header ? checksum(data, HEADER + l->len) : checksum(data + HEADER, l->len);
}

void settings_init(struct settings *s)
{
	for (size_t i = 0; i < SETTINGS_FILES; i++)
		memcpy(s->values[i], layouts[i].defaults, SETTINGS_MAX);
}

const char *settings_file_name(enum settings_file file)
{
	return layouts[file].file;
}

static bool valid(const struct layout *l, const uint8_t *data, size_t len)
{
	return len == HEADER + l->len + CHECKSUM && get_le32(data + HEADER - 4) == l->len && get_le16(data + HEADER + l->len) == file_checksum(l, data);
}

bool settings_read(struct settings *s, enum settings_file file, const uint8_t *data, size_t len)
{
	const struct layout *l = &layouts[file];

	if (!valid(l, data, len))
		return false;
	memcpy(s->values[file], data + HEADER, l->len);
	return true;
}

static bool is_known(const struct layout *l, size_t at)
{
	for (size_t i = 0; i < sizeof(l->known) && l->known[i + 1]; i += 2) {
		if (at >= l->known[i] && at <= l->known[i + 1])
			return true;
	}
	return false;
}

bool settings_keep_unknown(struct settings *s, enum settings_file file, const uint8_t *data, size_t len)
{
	const struct layout *l = &layouts[file];

	if (!valid(l, data, len))
		return false;
	for (size_t i = 0; i < l->len; i++) {
		if (!is_known(l, i))
			s->values[file][i] = data[HEADER + i];
	}
	return true;
}

static void put_name(uint8_t *p, const char *name)
{
	memcpy(p, name, strlen(name));
}

void settings_write(struct buf *out, const struct settings *s, enum settings_file file)
{
	const struct layout *l = &layouts[file];
	uint8_t data[HEADER + SETTINGS_MAX + CHECKSUM] = { 0 };

	put_le32(data, NAMES);
	put_name(data + 4, l->vendor);
	put_name(data + 4 + NAME, "rekordbox");
	put_name(data + 4 + 2 * NAME, l->version);
	put_le32(data + HEADER - 4, (uint32_t)l->len);
	memcpy(data + HEADER, s->values[file], l->len);
	put_le32(data + HEADER + l->len, file_checksum(l, data));
	buf_add(out, data, HEADER + l->len + CHECKSUM);
}
