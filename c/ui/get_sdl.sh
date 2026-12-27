#!/usr/bin/env bash
set -euo pipefail

# Fetches SDL 3 and builds it into c/sdl, for systems that have no package of it, such as Ubuntu 24.04.
# app/build.rs finds it there. Only the parts that the app uses: windows, input and drawing.

readonly C_VERSION="3.4.22"
readonly C_SHA256="60311d7eb782ba4db8dcf29c01c25e04071973a464a31dd96016dcdbe3ec9427"
readonly C_URL="https://github.com/libsdl-org/SDL/releases/download/release-${C_VERSION}/SDL3-${C_VERSION}.tar.gz"

G_HERE="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
G_TARGET="${G_HERE%/ui}/sdl"
G_WORK="$(mktemp -d)"
trap 'rm -rf -- "${G_WORK}"' EXIT

#
# Stops when a program that is needed is not there
#

need() {
	local L_TOOL

	for L_TOOL in "$@"; do
		if ! command -v "${L_TOOL}" > /dev/null; then
			printf '%s\n' "error: ${L_TOOL} is needed" >&2
			exit 1
		fi
	done
}

need curl sha256sum tar cmake cc

printf '%s\n' "fetching SDL ${C_VERSION}"
curl -sSfL -o "${G_WORK}/sdl.tar.gz" "${C_URL}"
printf '%s  %s\n' "${C_SHA256}" "${G_WORK}/sdl.tar.gz" | sha256sum --check --quiet
tar -xzf "${G_WORK}/sdl.tar.gz" -C "${G_WORK}"

printf '%s\n' "building it, which takes a few minutes"
if ! cmake -S "${G_WORK}/SDL3-${C_VERSION}" -B "${G_WORK}/build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
	-DCMAKE_INSTALL_PREFIX="${G_TARGET}" -DCMAKE_INSTALL_LIBDIR=lib -DSDL_SHARED=OFF -DSDL_STATIC=ON \
	-DSDL_TEST_LIBRARY=OFF -DSDL_TESTS=OFF -DSDL_EXAMPLES=OFF -DSDL_AUDIO=OFF -DSDL_CAMERA=OFF -DSDL_JOYSTICK=OFF \
	-DSDL_HAPTIC=OFF -DSDL_SENSOR=OFF -DSDL_X11_XSCRNSAVER=OFF -DSDL_X11_XTEST=OFF \
	> "${G_WORK}/configure.log" 2>&1; then
	tail -n 30 -- "${G_WORK}/configure.log" >&2
	printf '%s\n' "error: SDL cannot be built here; the packages it needs are in README.md" >&2
	exit 1
fi
if ! cmake --build "${G_WORK}/build" --parallel "$(nproc)" > "${G_WORK}/build.log" 2>&1; then
	tail -n 30 -- "${G_WORK}/build.log" >&2
	exit 1
fi
# The app is a position-independent program, so all of SDL has to be that too. Better to find out here than there.
if ! cc -shared -o "${G_WORK}/try.so" -Wl,--whole-archive "${G_WORK}/build/libSDL3.a" -Wl,--no-whole-archive \
	> "${G_WORK}/link.log" 2>&1; then
	head -n 5 -- "${G_WORK}/link.log" >&2
	printf '%s\n' "it was built with:" >&2
	grep -h 'C_FLAGS' -- "${G_WORK}/build/CMakeFiles/SDL3-static.dir/flags.make" >&2 || true	# only information
	cc --version | sed -n '1p' >&2
	cmake --version | sed -n '1p' >&2
	printf '%s\n' "error: the app cannot use this SDL; c/sdl was left as it was" >&2
	exit 1
fi
rm -rf -- "${G_TARGET}"
cmake --install "${G_WORK}/build" > /dev/null
# app/build.rs compares it with this script, to notice an SDL that was built in an older way.
cp -- "${BASH_SOURCE[0]}" "${G_TARGET}/built_by.sh"
printf '%s\n' "SDL ${C_VERSION} is in ${G_TARGET}, and the app can link it"
