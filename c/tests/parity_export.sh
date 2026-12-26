#!/usr/bin/env bash
set -euo pipefail

#
# Lets rbtool, the app and the export the app had in Rust do the same exports, one after the other
# on the same drive, and compares the whole drives after each. The app and its earlier code also take
# the same things off a drive, and look for unused files and changed cues on it.
# usage: tests/parity_export.sh RBTOOL_BINARY RUSTREF_BINARY REKORDCRATE_DATA_DIR
#

if [[ "$#" -ne 3 ]]; then
	printf '%s\n' "usage: parity_export.sh RBTOOL RUSTREF DATA_DIR" >&2
	exit 2
fi

readonly C_RBTOOL="$1"
readonly C_RUSTREF="$2"
readonly C_DEMO="$3/complete_export/demo_tracks"
readonly C_ANLZ1="${C_DEMO}/PIONEER/USBANLZ/P016/0000875E/ANLZ0000"
readonly C_ANLZ2="${C_DEMO}/PIONEER/USBANLZ/P053/0001D21F/ANLZ0000"

G_TMP="$(mktemp -d)"
trap 'rm -rf -- "${G_TMP}"' EXIT
G_COUNT=0
G_STEPS=0
G_ANLZ="${C_ANLZ1}"
G_FAILED=0
readonly C_SRC="${G_TMP}/src"

#
# Writes a line of a list; its parts are the arguments
#

line() {
	local L_FIRST="$1"

	shift
	printf '%s' "${L_FIRST}"
	if [[ "$#" -gt 0 ]]; then
		printf '\t%s' "$@"
	fi
	printf '\n'
}

#
# Writes the lines of a track with all the usual fields
# usage: track ID FILE TITLE ARTIST ALBUM
#

track() {
	line track "$1" "$2"
	line title "$3"
	line artist "$4"
	line album "$5"
	line genre "Techno"
	line key "8A"
	line duration 172
	line bpm100 12800
	line samples 7604352
	line sample-rate 44100
	line bitrate 320
	line analysis "${G_ANLZ}"
}

#
# Prints the key and the files of a test picture
#

picture() {
	local L_KEY

	L_KEY="$(< "${C_SRC}/p$1.key")"
	line picture "${L_KEY}" "${C_SRC}/p$1_small.jpg" "${C_SRC}/p$1_large.jpg"
}

#
# Does one export in the three ways and compares the drives
# usage: compare NAME; the list is ${G_TMP}/list
#

compare() {
	local L_NAME="$1"
	local L_OK=1

	"${C_RBTOOL}" export "${G_TMP}/c" "${G_TMP}/list" > "${G_TMP}/c.out" 2>&1 || L_OK=0
	"${C_RUSTREF}" export "${G_TMP}/rust" "${G_TMP}/list" > "${G_TMP}/rust.out" 2>&1 || L_OK=0
	# Memory that is given back is overwritten, so that using it later shows.
	MALLOC_PERTURB_=165 "${C_RUSTREF}" export-app "${G_TMP}/app" "${G_TMP}/list" > "${G_TMP}/app.out" 2>&1 || L_OK=0
	if ! diff -r -q -x backup -- "${G_TMP}/c" "${G_TMP}/rust"; then
		L_OK=0
	fi
	if ! diff -r -q -x backup -- "${G_TMP}/app" "${G_TMP}/rust"; then
		L_OK=0
	fi
	if ! cmp -s -- "${G_TMP}/app.out" "${G_TMP}/rust.out"; then
		L_OK=0
	fi
	G_COUNT=$((G_COUNT + 1))
	if [[ "${L_OK}" -eq 0 ]]; then
		printf 'DIFFERENT: %s\n' "${L_NAME}"
		cat -- "${G_TMP}/c.out" "${G_TMP}/rust.out" "${G_TMP}/app.out"
		G_FAILED=$((G_FAILED + 1))
	fi
}

#
# Checks that the C program said something: that the export did what it is meant to test
#

said() {
	if ! grep -q -- "$1" "${G_TMP}/c.out"; then
		printf 'NOT SAID: %s\n' "$1"
		cat -- "${G_TMP}/c.out"
		G_FAILED=$((G_FAILED + 1))
	fi
}

#
# Takes something off the drives with the code the app had, and with what it does now
# usage: remove NAME KIND ID...; see the command in rustref
#

remove() {
	local L_NAME="$1"
	local L_OK=1

	shift
	"${C_RUSTREF}" read-drive "${G_TMP}/app" > "${G_TMP}/c.out" || L_OK=0
	"${C_RUSTREF}" remove "${G_TMP}/rust" "$@" > "${G_TMP}/rust.out" 2>&1 || L_OK=0
	MALLOC_PERTURB_=165 "${C_RUSTREF}" remove-app "${G_TMP}/app" "$@" > "${G_TMP}/app.out" 2>&1 || L_OK=0
	if ! diff -r -q -x backup -- "${G_TMP}/app" "${G_TMP}/rust"; then
		L_OK=0
	fi
	if ! cmp -s -- "${G_TMP}/app.out" "${G_TMP}/rust.out"; then
		L_OK=0
	fi
	G_STEPS=$((G_STEPS + 1))
	if [[ "${L_OK}" -eq 0 ]]; then
		printf 'DIFFERENT: %s\n' "${L_NAME}"
		cat -- "${G_TMP}/c.out" "${G_TMP}/rust.out" "${G_TMP}/app.out"
		G_FAILED=$((G_FAILED + 1))
	fi
}

#
# Copies the drive of the app, to go on with it after a removal
#

keep() {
	rm -rf -- "${G_TMP}/kept"
	cp -r -- "${G_TMP}/app" "${G_TMP}/kept"
}

#
# Looks for unused files and changed cues on the drive, with the code the app had and with what it does now
#

look() {
	local L_NAME="$1"
	local L_EXPECTED="$2"

	G_STEPS=$((G_STEPS + 1))
	if ! "${C_RUSTREF}" look "${G_TMP}/app" > "${G_TMP}/app.out" || [[ "$(cat -- "${G_TMP}/app.out")" != "${L_EXPECTED}" ]]; then
		printf 'DIFFERENT: %s\n' "${L_NAME}"
		cat -- "${G_TMP}/app.out"
		G_FAILED=$((G_FAILED + 1))
	fi
}

#
# Begins with three copies of a drive
#

start() {
	rm -rf -- "${G_TMP}/c" "${G_TMP}/rust" "${G_TMP}/app"
	cp -r -- "$1" "${G_TMP}/c"
	cp -r -- "$1" "${G_TMP}/rust"
	cp -r -- "$1" "${G_TMP}/app"
	chmod -R u+w -- "${G_TMP}/c" "${G_TMP}/rust" "${G_TMP}/app"
}

mkdir -- "${C_SRC}" "${C_SRC}/other" "${G_TMP}/empty"
"${C_RUSTREF}" pictures "${C_SRC}"
for G_NAME in one two three four "Ünï 𝄞 a:b"; do
	printf 'music of %s\n' "${G_NAME}" > "${C_SRC}/${G_NAME}.mp3"
done
printf 'another one\n' > "${C_SRC}/other/one.mp3"
printf 'flac\n' > "${C_SRC}/song.x.FLAC"
printf 'ogg\n' > "${C_SRC}/song.ogg"

#
# A new drive
#

start "${G_TMP}/empty"
{
	line category "Mood" "Dark" "Happy"
	line category "Where" "Club" "Dark"
	track 1 "${C_SRC}/one.mp3" "One" "DJ/A" "First."
	line tag "Mood" "Dark"
	line tag "Where" "Dark"
	line tag "Nothing" "Dark"
	line comment "tab and \"quote\" \\"
	line date-added "2024/3/7 12:00"
	line release-date "20230102"
	line rating 4
	line color 3
	line year 2023
	line track-no 7
	line autoload 1
	line cue memory 1000 0 2 "Start"
	line cue A 2000 4000 5 "é𝄞"
	line cue H 1500 0 0 ""
	picture 0
	track 5 "${C_SRC}/other/one.mp3" "Other" "dj/a" "First."
	picture 0
	track 3 "${C_SRC}/two.mp3" "" "" ""
	line key "  a key of more than thirty-one characters "
	line release-date "2023"
	picture 1
	track 4 "${C_SRC}/Ünï 𝄞 a:b.mp3" "Ünï 𝄞" "Björk" "…"
	track 6 "${C_SRC}/song.x.FLAC" "Flac" "DJ/A" "First."
	track 7 "${C_SRC}/missing.mp3" "Missing" "x" "y"
	track 8 "${C_SRC}/song.ogg" "Ogg" "x" "y"
	line folder 10 0 "Sets"
	line playlist 11 10 "Night" 1 3 5 3 99 7
	line playlist 12 10 "Night" 4
	line folder 13 10 "Deep"
	line playlist 14 13 "Night" 6
	line playlist 15 0 "Empty"
} > "${G_TMP}/list"
compare "new drive"
said "5 tracks copied, 0 updated"
said "track 7 was left out: file not found"
said "track 8 was left out: file type"
compare "the same again"
said "0 tracks copied, 5 updated"

#
# Changes: names, a file, a picture, a file that is gone from the computer or from the drive
#

printf 'longer music than before\n' > "${C_SRC}/one.mp3"
rm -f -- "${C_SRC}/two.mp3" "${G_TMP}/c/Contents/Björk/…/Ünï 𝄞 a_b.mp3" "${G_TMP}/rust/Contents/Björk/…/Ünï 𝄞 a_b.mp3" "${G_TMP}/app/Contents/Björk/…/Ünï 𝄞 a_b.mp3"
{
	line copy-changed
	line device-name "  My stick "
	line category "Where" "Dark" "New"
	line category "Mood" "Happy"
	track 1 "${C_SRC}/one.mp3" "One, renamed" "Someone else" "First."
	line tag "Where" "Dark"
	picture 2
	track 3 "${C_SRC}/two.mp3" "gone here" "" ""
	track 4 "${C_SRC}/Ünï 𝄞 a:b.mp3" "Back" "Björk" "…"
	picture 1
	track 5 "${C_SRC}/other/one.mp3" "Other" "dj/a" "First."
	line cue memory 1000 0 2 "Start"
	line cue A 2000 4000 5 "é𝄞"
	picture 3
	G_ANLZ="${C_ANLZ2}"
	track 9 "${C_SRC}/three.mp3" "Three" "DJ/A" "First."
	G_ANLZ="${C_ANLZ1}"
	line folder 10 0 "Sets, renamed"
	line playlist 12 10 "Night" 9 4
	line playlist 11 10 "Day" 1 3
	line playlist 20 10 "Night" 9
} > "${G_TMP}/list"
compare "changes"
said "3 tracks copied, 1 updated"

#
# Taking things off this drive, each time from the state it has now
#

keep
for G_ID in 1 2 3 4 5 6 7 99; do
	for G_KIND in list list-only tracks; do
		start "${G_TMP}/kept"
		remove "${G_KIND} ${G_ID}" "${G_KIND}" "${G_ID}"
	done
done
start "${G_TMP}/kept"
remove "several tracks" tracks 5 1 99 3
remove "the last tracks" tracks 2 4 6 7

#
# Files without a track, and cues that a player changed: the analysis of another track stands in
#

start "${G_TMP}/kept"
look "after an export" "0 unused, 0 edited"
mkdir -p -- "${G_TMP}/app/Contents/Old/Album"
cp -- "${C_SRC}/one.mp3" "${G_TMP}/app/Contents/Old/Album/ä.mp3"
cp -- "${C_SRC}/one.mp3" "${G_TMP}/app/Contents/Old/._one.mp3"
printf 'x' > "${G_TMP}/app/PIONEER/Artwork/old.jpg"
touch -d '1 minute ago' -- "${G_TMP}/app/.Recordbox/cues.json"
for G_FILE in "${G_TMP}"/app/PIONEER/USBANLZ/*/*/ANLZ0000.EXT; do
	if [[ -n "$("${C_RBTOOL}" cues "${G_FILE}")" ]]; then
		cp -- "${G_FILE}" "${G_TMP}/cued.EXT"
		cp -- "${G_FILE%.EXT}.DAT" "${G_TMP}/cued.DAT"
	fi
done
for G_EXT in DAT EXT; do
	for G_FILE in "${G_TMP}"/app/PIONEER/USBANLZ/*/*/ANLZ0000."${G_EXT}"; do
		cp -- "${G_TMP}/cued.${G_EXT}" "${G_FILE}"
	done
done
look "after a player" "2 unused, 5 edited"
start "${G_TMP}/kept"

#
# Cues that stay as they are on the drive
#

{
	line keep-cues
	track 1 "${C_SRC}/one.mp3" "One" "Someone else" "First."
	line cue B 9000 0 7 "not used"
	track 10 "${C_SRC}/four.mp3" "Four" "New" "New"
	line cue C 9000 9500 8 "used"
} > "${G_TMP}/list"
compare "cues of the drive"

#
# Removing: a folder with a folder in it, and the tracks no other playlist has
#

{
	line remove-unused
	line remove-list 1
	line remove-list 77
	track 10 "${C_SRC}/four.mp3" "Four" "New" "New"
	line playlist 30 0 "Kept" 10 1
} > "${G_TMP}/list"
compare "removing a folder"
said "[1-9] removed"

{
	line remove-unused
	line fat32
	line remove-list 6
	track 11 "${C_SRC}/three.mp3" "$(printf '%*s' 300 "" | tr ' ' 'x')" "$(printf '%*s' 80 "" | sed 's/ /é/g')" "b"
} > "${G_TMP}/list"
compare "FAT32"

#
# A drive that rekordbox made, with its two tracks and the library of the computer
#

start "${C_DEMO}"
G_NUMBER=0
for G_SIZE in 6899624 5124342; do
	G_NUMBER=$((G_NUMBER + 1))
	truncate -s "${G_SIZE}" -- "${C_SRC}/Demo Track ${G_NUMBER}.mp3"
	for G_DRIVE in c rust app; do
		mkdir -p -- "${G_TMP}/${G_DRIVE}/Contents/Loopmasters/UnknownAlbum"
		cp -- "${C_SRC}/Demo Track ${G_NUMBER}.mp3" "${G_TMP}/${G_DRIVE}/Contents/Loopmasters/UnknownAlbum/"
	done
done
{
	track 1 "${C_SRC}/Demo Track 2.mp3" "Demo Track 2" "Loopmasters" ""
	track 2 "${C_SRC}/Demo Track 1.mp3" "other title" "LOOPMASTERS" ""
	track 3 "${C_SRC}/one.mp3" "One" "Loopmasters" ""
	line playlist 1 0 "New" 2 1 3
} > "${G_TMP}/list"
compare "drive of rekordbox"
said "1 tracks copied, 2 updated"
compare "drive of rekordbox again"
said "0 tracks copied, 3 updated"
remove "a track of rekordbox" tracks 1
remove "a playlist of rekordbox" list 1
remove "a history that is not there" history 77
start "$3/pdb/num_rows"
for G_DRIVE in rust app; do
	mkdir -p -- "${G_TMP}/${G_DRIVE}/PIONEER/rekordbox"
	mv -- "${G_TMP}/${G_DRIVE}/export.pdb" "${G_TMP}/${G_DRIVE}/PIONEER/rekordbox/"
done
remove "a track of a large drive" tracks 1 2 3 1000
remove "a playlist of a large drive" list 1
remove "a history of a large drive" history 1

printf '%d exports and %d other steps, %d different\n' "${G_COUNT}" "${G_STEPS}" "${G_FAILED}"
if [[ "${G_FAILED}" -ne 0 ]]; then
	exit 1
fi
