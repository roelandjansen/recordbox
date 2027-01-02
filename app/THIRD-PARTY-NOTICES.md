# Third-party notices

## DUCC0

The high precision beat analyser uses a Rust adaptation of the real FFT and unity roots from
[DUCC0](https://gitlab.mpcdf.mpg.de/mtr/ducc/-/tree/3d28aadfd8bb0219e3df188613dbbcdfffccc3cd).
The notice below covers `fft/fft1d_impl.h` and `math/unity_roots.h` under the BSD 3-Clause licence.

```text
This file is part of the ducc FFT library

Copyright (C) 2010-2023 Max-Planck-Society
Copyright (C) 2019 Peter Bell

For the odd-sized DCT-IV transforms:
  Copyright (C) 2003, 2007-14 Matteo Frigo
  Copyright (C) 2003, 2007-14 Massachusetts Institute of Technology

Authors: Martin Reinecke, Peter Bell

Copyright (C) 2019-2021 Max-Planck-Society
   Author: Martin Reinecke

All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.
* Redistributions in binary form must reproduce the above copyright notice, this
  list of conditions and the following disclaimer in the documentation and/or
  other materials provided with the distribution.
* Neither the name of the copyright holder nor the names of its contributors may
  be used to endorse or promote products derived from this software without
  specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## MusicalKeyCNN

The optional Enhanced key detector uses an adaptation in C of
[MusicalKeyCNN by Alexander Sommer](https://github.com/a1ex90/MusicalKeyCNN/tree/61d8fc170f262410f66a12057adffc5aceea0b2c).
Choosing Enhanced downloads its checkpoint on first use.

```text
MIT License

Copyright (c) 2025 Alexander Sommer

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## rekordcrate

The names and values of the player settings (`src/export/settings_fields.rs`) are generated from
`src/setting.rs` of [rekordcrate](https://github.com/Holzhaus/rekordcrate).

```text
Copyright (c) 2026 Jan Holthuis <jan.holthuis@rub.de>

This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy
of the MPL was not distributed with this file, You can obtain one at
http://mozilla.org/MPL/2.0/.

SPDX-License-Identifier: MPL-2.0
```

## SDL

Only in a program that is built with the SDL of `c/ui/get_sdl.sh`: [SDL](https://www.libsdl.org), for the windows.

```text
Copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>
  
This software is provided 'as-is', without any express or implied
warranty.  In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:
  
1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required. 
2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.
3. This notice may not be removed or altered from any source distribution.

```

## epaint

`c/ui/paint.c` makes shapes into triangles with the method of epaint 0.31.1, the drawing part of [egui](https://github.com/emilk/egui) (MIT or Apache-2.0; used here under MIT).
`c/ui/react.c` decides which control the mouse is for, and what is a click and what is dragging, by the rules of egui itself.
`c/ui/focus.c` decides which control the keyboard is for, by the rules of egui, but for dialogs, in which the Tab key goes around.
`c/ui/layers.c` places layers and keeps their order by the rules of egui.
`c/ui/mouse.c` tells what the mouse did, by the rules of egui.
`c/ui/held.c` tells which keys repeat and which modifiers fit, by the rules of egui.
`c/ui/wake.c` tells when the next picture is due, by the rules of egui.
`c/ui/layout.c` tells where the next control goes, by the rules of egui.
`c/ui/scene.c` makes what cannot be used paler, and puts layers in order, as egui does.
`app/src/style.rs` begins with the colours and distances of egui.
`app/src/context.rs` makes pictures in the order of egui, and zooms with the same keys.
`app/src/gui/keys.rs` and `app/src/gui/events.rs` name keys and events as egui does.
`app/src/gui/places.rs` has the kinds of layers and the ways to lay out controls of egui.
`app/src/gui/space.rs` and `app/src/gui/colour.rs` calculate with places, sizes and colours as egui, emath and ecolor do.
`c/ui/menu.c` opens, places and closes menus by the rules of egui as well.
`c/ui/list.c` opens and closes lists by the rules of egui, and `control_face` in `c/ui/controls.c` draws its fields and items.
`c/ui/button.c` gives buttons, boxes to tick and radio buttons the sizes and shapes of egui's, and `paint_disc` and `paint_ellipse` in `c/ui/paint.c` draw discs and ellipses as epaint does.
`c/ui/slider.c` and `c/ui/bar.c` give sliders and progress bars the rules and the looks of egui.
`c/ui/tip.c` shows and places tips by the rules of egui.
`c/ui/area.c` scrolls lists and draws their bars by the rules of egui, but for some differences.
`c/ui/field.c` and `c/ui/number.c` are fields for text and numbers by the rules of egui, but for some differences.

```text
Copyright (c) 2018-2021 Emil Ernerfeldt <emil.ernerfeldt@gmail.com>

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

## stb_truetype and stb_image

`c/third_party/stb_truetype.h` 1.28, which reads font files, and `c/third_party/stb_image.h`, which reads pictures, are from [stb](https://github.com/nothings/stb), unchanged. MIT or public domain; used here under MIT. stb_image is that of commit 9fb4c3e (2026-11-01): 2.31 to 2.34 read some progressive JPEG files wrongly, see `c/tests/test_picture.c`.

```text
Copyright (c) 2017 Sean Barrett
Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Fonts

The program has fonts in it: Inter and Noto Emoji (SIL Open Font License 1.1), Ubuntu Light (Ubuntu Font Licence 1.0) and emoji-icon-font (MIT). [assets/fonts/README.md](assets/fonts/README.md) says whose they are; their licences are beside it.

## symphonia-bundle-mp3, symphonia-codec-aac, symphonia-codec-vorbis and symphonia-core

`c/src/mp3.c`, `c/src/mp3.h` and `c/src/mp3_tables.h`, which read the sound of MP3 files, `c/src/aac.c`, `c/src/aac.h` and `c/src/aac_tables.h`, which read that of AAC files, `c/src/vorbis.c` and `c/src/vorbis.h`, which read that of Ogg Vorbis files, and `c/src/unmix.c` and `c/src/unmix.h`, which the last two use, are a translation to C of parts of [symphonia-bundle-mp3, symphonia-codec-aac, symphonia-codec-vorbis and symphonia-core](https://github.com/pdeljanov/Symphonia) 0.5.5, Copyright (c) 2019-2022 The Project Symphonia Developers. These ten files are under the Mozilla Public License 2.0, which is at <https://mozilla.org/MPL/2.0/>.
