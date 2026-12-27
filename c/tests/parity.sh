#!/usr/bin/env bash
set -euo pipefail

#
# Compares the C code with the app's own code, byte for byte.
# usage: tests/parity.sh PARITY_BINARY RUSTREF_BINARY TEST_DRIVE_BINARY TEST_TAGS_BINARY REKORDCRATE_DATA_DIR
#

if [[ "$#" -ne 5 ]]; then
	printf '%s\n' "usage: parity.sh PARITY RUSTREF TEST_DRIVE TEST_TAGS DATA_DIR" >&2
	exit 2
fi

readonly C_PARITY="$1"
readonly C_RUSTREF="$2"
readonly C_DRIVE="$3"
readonly C_TAGS="$4"
readonly C_DATA="$5"

G_TMP="$(mktemp -d)"
trap 'rm -rf -- "${G_TMP}"' EXIT
G_COUNT=0
G_FAILED=0

#
# Runs one command in both programs and compares the output
#

compare() {
	local L_CMD="$1"
	local L_FILE="$2"
	local L_MODE="${3:-}"
	local L_OK=1

	rm -f -- "${G_TMP}/c" "${G_TMP}/rust"
	if [[ -n "${L_MODE}" ]]; then
		"${C_PARITY}" "${L_CMD}" "${L_FILE}" "${G_TMP}/c" "${L_MODE}" || L_OK=0
		"${C_RUSTREF}" "${L_CMD}" "${L_FILE}" "${G_TMP}/rust" "${L_MODE}" || L_OK=0
	elif [[ "${L_CMD}" == "rewrite" ]]; then
		"${C_PARITY}" "${L_CMD}" "${L_FILE}" "${G_TMP}/c" || L_OK=0
		"${C_RUSTREF}" "${L_CMD}" "${L_FILE}" "${G_TMP}/rust" || L_OK=0
	else
		"${C_PARITY}" "${L_CMD}" "${L_FILE}" > "${G_TMP}/c" || L_OK=0
		"${C_RUSTREF}" "${L_CMD}" "${L_FILE}" > "${G_TMP}/rust" || L_OK=0
	fi
	if [[ ! -s "${G_TMP}/c" ]] || ! cmp -- "${G_TMP}/c" "${G_TMP}/rust"; then
		L_OK=0
	fi

	G_COUNT=$((G_COUNT + 1))
	if [[ "${L_OK}" -eq 0 ]]; then
		printf 'DIFFERENT: %s %s %s\n' "${L_CMD}" "${L_MODE}" "${L_FILE}"
		G_FAILED=$((G_FAILED + 1))
	fi
}

#
# Writes strings around every limit of the encoding
#

make_strings() {
	local L_LEN

	printf '%s\n' "" "Pink" "DEOQ91710032" "Ünïcødé ✓" "𝄞 clef" "tab	inside"
	for L_LEN in 125 126 127 254 255 256 300; do
		printf '%*s\n' "${L_LEN}" "" | tr ' ' 'x'
		printf '%*s\n' "${L_LEN}" "" | sed 's/ /é/g'
		printf '%*s\n' "${L_LEN}" "" | sed 's/ /𝄞/g'
		printf '%*s𝄞\n' "${L_LEN}" "" | tr ' ' 'y'
	done
}

#
# Writes artists, albums and file names, with tabs between: what a drive cannot have, and
# lengths around the limit
#

make_names() {
	local L_LEN
	local L_LONG

	printf '%s\t%s\t%s\n' "" "" "a.mp3"
	printf '%s\t%s\t%s\n' "AC/DC" "Back: In ~ Black?" 'a "b" <c>|*.flac'
	printf '%s\t%s\t%s\n' " . " "..." "x..mp3"
	printf '%s\t%s\t%s\n' "Dr. " "Vol. 1." "no extension"
	printf '%s\t%s\t%s\n' "  Ünïcødé 𝄞" "日本語　" ".hidden"
	printf '%s\t%s\t%s\n' "a\\b" "$(printf '\001\177\302\205x')" "name. .wav"
	printf '%s\t%s\t%s\n' "🚀" "e.g." "song.Mp3"
	for L_LEN in 40 43 44 45 46 47 48 49 50 80; do
		L_LONG="$(printf '%*s' "${L_LEN}" "" | sed 's/ /é/g')"
		printf '%s\t%s\t%s\n' "${L_LONG}" "${L_LONG}. x" "${L_LONG}.mp3"
		printf '%s\t%s\t%s\n' "${L_LONG} . y" "𝄞${L_LONG}" "${L_LONG} .aiff"
	done
	printf '%s\t%s\t%s\n' "x" "y" "a.$(printf '%*s' 60 "" | tr ' ' 'e')"
}

#
# Splits what the analysis command writes, three files one after the other, into a .DAT and a .EXT file
#

split_analysis() {
	local L_FROM="$1"
	local L_BASE="$2"
	local L_DAT
	local L_EXT

	L_DAT="$(od -An -tu4 --endian=big -j 8 -N 4 -- "${L_FROM}" | tr -d ' ')"
	L_EXT="$(od -An -tu4 --endian=big -j "$((L_DAT + 8))" -N 4 -- "${L_FROM}" | tr -d ' ')"
	head -c "${L_DAT}" -- "${L_FROM}" > "${L_BASE}.DAT"
	tail -c "+$((L_DAT + 1))" -- "${L_FROM}" | head -c "${L_EXT}" > "${L_BASE}.EXT" || true	# head stops tail early
}

#
# Writes notes of the app about a drive, one on each line
#

make_notes() {
	printf '%s\n' '{ "bg_color": 5 }' '{"bg_color":255,"new":[1,-2.5e+3,{"a":[null,true,"\u00e9"]},{},[]]}'
	printf '%s\n' '{"all":false,"playlists":[12,-3,9223372036854775807,-9223372036854775808],"auto":true,"cues":false,"library":"a \"b\" \ud834\udd1e é\n"}'
	printf '%s\n' '{"all":true}' '{"12":4294967295,"-3":1,"345":20}' '{}'
}

#
# Makes one music file, unless this ffmpeg cannot make that kind
#

make_song() {
	local L_FILE="$1"

	shift
	ffmpeg -v quiet -nostdin -y -f lavfi -i 'sine=440:d=1.3:r=44100' "$@" -metadata title='Tïtle ✓' -metadata artist=Artist \
		-metadata album=Album -metadata genre=House -metadata comment='A comment' -metadata album_artist=AA -metadata composer=Composer \
		-metadata date=2024-05-31 -metadata track=3/12 -metadata disc=1/2 -metadata publisher=Label -metadata grouping=Group \
		-metadata TKEY=8A -metadata initialkey=8A -- "${L_FILE}" || rm -f -- "${L_FILE}"
}

#
# Makes music files: those of the test, and if ffmpeg is there, some of a real program
#

make_songs() {
	local L_DIR="$1"
	local L_COVER="${L_DIR}/cover"
	local -a L_PICTURE=(-map 0 -map 1 -c:v copy -disposition:v attached_pic)

	"${C_TAGS}" --write "${L_DIR}"
	# These have something that the Rust code gave up on, or read wrongly.
	rm -f -- "${L_DIR}"/lost-*
	if ! command -v ffmpeg > /dev/null; then
		printf '%s\n' "no ffmpeg: only the music files of the test are compared" >&2
		return
	fi
	mkdir -- "${L_COVER}"
	ffmpeg -v quiet -nostdin -f lavfi -i 'color=red:s=32x32:d=1' -frames:v 1 "${L_COVER}/c.png"
	ffmpeg -v quiet -nostdin -f lavfi -i 'color=blue:s=32x32:d=1' -frames:v 1 "${L_COVER}/c.jpg"
	make_song "${L_DIR}/f-cbr.mp3" -b:a 128k
	make_song "${L_DIR}/f-vbr.mp3" -q:a 4
	make_song "${L_DIR}/f-plain.mp3" -b:a 320k -write_xing 0
	make_song "${L_DIR}/f-mono.mp3" -b:a 64k -ac 1 -ar 22050 -id3v2_version 3 -write_id3v1 1
	make_song "${L_DIR}/f-old.mp3" -b:a 64k -id3v2_version 0 -write_id3v1 1
	make_song "${L_DIR}/f-png.mp3" -i "${L_COVER}/c.png" -map 0 -map 1 -c:v copy
	make_song "${L_DIR}/f-jpg.mp3" -i "${L_COVER}/c.jpg" -map 0 -map 1 -c:v copy -id3v2_version 3
	make_song "${L_DIR}/f-16.flac" -sample_fmt s16
	make_song "${L_DIR}/f-24.flac" -sample_fmt s32
	make_song "${L_DIR}/f-png.flac" -i "${L_COVER}/c.png" "${L_PICTURE[@]}"
	make_song "${L_DIR}/f-a.ogg" -c:a libvorbis
	make_song "${L_DIR}/f-a.aac"
	make_song "${L_DIR}/f-id3.aac" -write_id3v2 1
	make_song "${L_DIR}/f-a.m4a"
	make_song "${L_DIR}/f-fast.m4a" -movflags faststart
	make_song "${L_DIR}/f-jpg.m4a" -i "${L_COVER}/c.jpg" "${L_PICTURE[@]}"
	make_song "${L_DIR}/f-alac.m4a" -c:a alac
	make_song "${L_DIR}/f-flac.mp4" -c:a flac -strict -2
	make_song "${L_DIR}/f-mp3.mp4" -c:a libmp3lame
	make_song "${L_DIR}/f-16.wav"
	make_song "${L_DIR}/f-24.wav" -c:a pcm_s24le
	make_song "${L_DIR}/f-float.wav" -c:a pcm_f32le
	make_song "${L_DIR}/f-a.aiff"
	make_song "${L_DIR}/f-id3.aiff" -write_id3v2 1
	rm -r -- "${L_COVER}"
}

#
# Whether two drives are the same, apart from the journal and the backups
#

same_drive() {
	diff -r -q -x backup -x journal -- "$1" "$2" > /dev/null 2>&1
}

#
# Lets one program change a drive and die at every step, and the other one recover the drive
# usage: recover_each NAME RECOVERING_PROGRAM CHANGING_PROGRAM
#

recover_each() {
	local L_NAME="$1"
	local L_RECOVER="$2"
	local L_CHANGE="$3"
	local L_STEP=1
	local L_STATUS=3
	local L_UNDONE=0
	local L_FINISHED=0
	local L_WORK="${G_TMP}/work"

	rm -rf -- "${G_TMP}/before" "${G_TMP}/after"
	mkdir -- "${G_TMP}/before"
	"${C_DRIVE}" make "${G_TMP}/before"
	cp -r -- "${G_TMP}/before" "${G_TMP}/after"
	"${L_CHANGE}" change "${G_TMP}/after" 0

	while [[ "${L_STEP}" -lt 200 ]]; do
		rm -rf -- "${L_WORK}"
		cp -r -- "${G_TMP}/before" "${L_WORK}"
		L_STATUS=0
		"${L_CHANGE}" change "${L_WORK}" "${L_STEP}" || L_STATUS="$?"
		if [[ "${L_STATUS}" -ne 3 ]]; then
			break
		fi
		G_COUNT=$((G_COUNT + 1))
		if ! "${L_RECOVER}" recover "${L_WORK}"; then
			printf 'NOT RECOVERED: %s, step %d\n' "${L_NAME}" "${L_STEP}"
			G_FAILED=$((G_FAILED + 1))
		elif [[ -e "${L_WORK}/.Recordbox/journal" ]]; then
			printf 'JOURNAL LEFT: %s, step %d\n' "${L_NAME}" "${L_STEP}"
			G_FAILED=$((G_FAILED + 1))
		elif same_drive "${L_WORK}" "${G_TMP}/before"; then
			L_UNDONE=$((L_UNDONE + 1))
		elif same_drive "${L_WORK}" "${G_TMP}/after"; then
			L_FINISHED=$((L_FINISHED + 1))
		else
			printf 'HALF CHANGED: %s, step %d\n' "${L_NAME}" "${L_STEP}"
			G_FAILED=$((G_FAILED + 1))
		fi
		L_STEP=$((L_STEP + 1))
	done
	printf '%s: %d undone, %d finished\n' "${L_NAME}" "${L_UNDONE}" "${L_FINISHED}"
	if [[ "${L_STATUS}" -ne 0 || "${L_UNDONE}" -eq 0 || "${L_FINISHED}" -eq 0 ]]; then
		G_FAILED=$((G_FAILED + 1))
	fi
}

while IFS= read -r -d '' G_FILE; do
	compare rows "${G_FILE}"
	compare rewrite "${G_FILE}"
done < <(find "${C_DATA}" -name '*.pdb' -print0)

# One export after the other is slow for the large file, and says no more than for a small one.
while IFS= read -r -d '' G_FILE; do
	for G_MODE in keep new odd browse repeat; do
		if [[ "${G_MODE}" == "repeat" && "$(wc -c < "${G_FILE}")" -gt 1000000 ]]; then
			continue
		fi
		compare library "${G_FILE}" "${G_MODE}"
	done
done < <(find "${C_DATA}" -name export.pdb -print0)

while IFS= read -r -d '' G_FILE; do
	for G_MODE in keep set; do
		compare tags "${G_FILE}" "${G_MODE}"
	done
done < <(find "${C_DATA}" -name exportExt.pdb -print0)

while IFS= read -r -d '' G_FILE; do
	compare reads "${G_FILE}"
	for G_MODE in own 'new cues' 'old cues' drive library moved read; do
		compare analysis "${G_FILE}" "${G_MODE}"
	done
done < <(find "${C_DATA}" -name 'ANLZ0000.DAT' -print0)

# The files above have no cues; one that was made has them, and a start of bar 1.
G_FILE="$(find "${C_DATA}" -name 'ANLZ0000.DAT' -print -quit)"
"${C_RUSTREF}" analysis "${G_FILE}" "${G_TMP}/made" own
split_analysis "${G_TMP}/made" "${G_TMP}/MADE"
compare reads "${G_TMP}/MADE.DAT"

while IFS= read -r -d '' G_FILE; do
	compare decode "${G_FILE}"
done < <(find "${C_DATA}" \( -name '*_page*.bin' -o -name 'ANLZ0000.DAT' \) -print0)

make_strings > "${G_TMP}/strings"
compare encode "${G_TMP}/strings"

while IFS= read -r -d '' G_FILE; do
	compare settings "${G_FILE}"
done < <(find "${C_DATA}" -name '*SETTING*.DAT' -print0)

make_names > "${G_TMP}/names"
compare names "${G_TMP}/names"

make_notes > "${G_TMP}/notes"
compare notes "${G_TMP}/notes"

# Tags of music files; prints what is different, and a last line with the numbers.
mkdir -- "${G_TMP}/songs"
make_songs "${G_TMP}/songs"
G_COUNT=$((G_COUNT + 1))
if ! "${C_RUSTREF}" songs 500 "${G_TMP}/songs"/* > "${G_TMP}/songs.txt"; then
	grep -v '^tags of' "${G_TMP}/songs.txt" | head -n 50 >&2 || true	# no line: it could not run
	printf '%s\n' "different: tags of music files" >&2
	G_FAILED=$((G_FAILED + 1))
fi
tail -n 1 "${G_TMP}/songs.txt"

recover_each "changed by C, recovered by the app" "${C_RUSTREF}" "${C_DRIVE}"
recover_each "changed by the app, recovered by C" "${C_PARITY}" "${C_RUSTREF}"

printf '%d comparisons, %d different\n' "${G_COUNT}" "${G_FAILED}"
if [[ "${G_COUNT}" -lt 2 || "${G_FAILED}" -ne 0 ]]; then
	exit 1
fi
