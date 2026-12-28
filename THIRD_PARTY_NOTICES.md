# Third-party notices

V1Z is MIT licensed (see `LICENSE`). It includes, builds or links the work of
others under the licenses below. Their licenses, not V1Z's, govern those parts.

## Built from source

| Component | Where | License | Changes |
| --- | --- | --- | --- |
| MilkDrop 2 (`vis_milk2`, Winamp and `nu` headers), Nullsoft | `third_party/milkdrop2` | BSD-3-Clause | Modified to build with clang outside Windows: `third_party/milkdrop2/port.patch` |
| NS-EEL header, Nullsoft | `third_party/milkdrop2/ns-eel2` | Zlib | |
| projectm-eval and its ns-eel2 shim, the projectM Team | `third_party/projectm-eval` | MIT | |
| dxvk-native Windows headers | `third_party/dxvk-native/windows` | Zlib | |
| Direct3D 9 and D3DX9 headers, the Wine project | `third_party/dxvk-native/directx` | LGPL-2.1-or-later | |
| `_mingw_unicode.h`, MinGW-w64 | `third_party/dxvk-native/directx` | Public domain | |
| stb_image 2.34, Sean Barrett | `third_party/stb` | MIT or public domain | |
| wgpu-hal 31.0.1, the gfx-rs developers | `third_party/wgpu-hal` | MIT or Apache-2.0 | Modified: `third_party/wgpu-hal.patch` |
| Noto Emoji melting face, Google | `android/res/drawable-nodpi/melt.png` | Apache-2.0 | |
| vkd3d-shader 2.2, the vkd3d project authors | Downloaded by `make` from <https://dl.winehq.org/vkd3d/source/vkd3d-2.2.tar.xz> | LGPL-2.1-or-later | Modified: `third_party/vkd3d.patch` |
| projectM, the projectM Team | `third_party/projectm` (submodule, used by `backend` built with `-tags projectm` and by the macOS `frontend`) | LGPL-2.1 | |

vkd3d-shader is linked as a shared library on macOS and Linux, and statically
in the WebAssembly, iOS, Android and Windows builds. The `backend` and the macOS
`frontend` link projectM statically. In every case the complete source of V1Z
and its build scripts is in this repository. The vkd3d-shader source is the
upstream release above plus `third_party/vkd3d.patch`, and the projectM source
is the unmodified commit the submodule points to, so you can rebuild and
relink V1Z against your own version of either library. The text of the LGPL is in
`third_party/LGPL-2.1.txt`.

The Linux `wpe` feature and the `cef` feature load WPE WebKit and the Chromium
Embedded Framework at run time. Those libraries ship with their own notices.

## MilkDrop 2

```
Copyright 2005-2013 Nullsoft, Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

  * Redistributions of source code must retain the above copyright notice,
    this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright notice,
    this list of conditions and the following disclaimer in the documentation
    and/or other materials provided with the distribution.

  * Neither the name of Nullsoft nor the names of its contributors may be used to
    endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT
OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## NS-EEL

```
Nullsoft Expression Evaluator Library (NS-EEL)
Copyright (C) 1999-2003 Nullsoft, Inc.

ns-eel.h: main application interface header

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

## dxvk-native

```
                  Copyright (c) 2017 Philip Rebohle
                  Copyright (c) 2019 Joshua Ashton
                  Copyright (c) 2019 Robin Kertels
                  Copyright (c) 2023 Jeffrey Ellison

                          zlib/libpng license

This software is provided 'as-is', without any express or implied
warranty. In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

– The origin of this software must not be misrepresented; you must not
  claim that you wrote the original software. If you use this software
  in a product, an acknowledgment in the product documentation would be
  appreciated but is not required.

– Altered source versions must be plainly marked as such, and must not
  be misrepresented as being the original software.

– This notice may not be removed or altered from any source distribution.
```

## projectm-eval

```
The MIT License (MIT)
=====================

Copyright © `2023` `The projectM Team`

Permission is hereby granted, free of charge, to any person
obtaining a copy of this software and associated documentation
files (the “Software”), to deal in the Software without
restriction, including without limitation the rights to use,
copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED “AS IS”, WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
OTHER DEALINGS IN THE SOFTWARE.
```

## Wine Direct3D 9 and D3DX9 headers

```
Copyright (C) 2002-2003 Jason Edmeades
Copyright (C) 2002-2003 Raphael Junqueira
Copyright (C) 2005 Oliver Stieber
Copyright (C) 2007, 2009 David Adam
Copyright (C) 2007, 2008, 2010 Tony Wasserka
Copyright 2008 Luis Busquets
Copyright 2010 Christian Costa
Copyright 2011 Dylan Smith
Copyright 2014 Kai Tietz

This library is free software; you can redistribute it and/or
modify it under the terms of the GNU Lesser General Public
License as published by the Free Software Foundation; either
version 2.1 of the License, or (at your option) any later version.

This library is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
Lesser General Public License for more details.
```

## vkd3d-shader

```
Copyright 2016-2026 the vkd3d project authors (see the file AUTHORS in the
vkd3d source for a complete list)

Vkd3d is free software; you can redistribute it and/or modify it under
the terms of the GNU Lesser General Public License as published by the
Free Software Foundation; either version 2.1 of the License, or (at your
option) any later version.
```

## stb_image

```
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

## wgpu-hal

Dual licensed under MIT or Apache-2.0. The texts are in
`third_party/wgpu-hal/LICENSE.MIT` and `third_party/wgpu-hal/LICENSE.APACHE`.

## Rust crates

These crates from crates.io are compiled into V1Z's Rust crates. Each crate's
source package carries its license text and copyright notice. Where a crate
offers a choice of licenses, V1Z uses it under MIT where offered, else the
first permissive license listed.

### MIT OR Apache-2.0

ahash 0.8.16, allocator-api2 0.2.22, alsa 0.11.0, android-activity 0.6.1, android_system_properties 0.1.7, anstream 1.0.1, anstyle 1.0.15, anstyle-parse 1.0.1, anstyle-query 1.1.6, anstyle-wincon 3.0.12, anyhow 1.0.105, arrayvec 0.7.9, as-raw-xcb-connection 1.0.1, ash 0.38.0+1.3.281, atomic-waker 1.1.2, autocfg 1.5.1, base64 0.22.1, base64 0.23.1, bit-set 0.11.1, bit-vec 0.10.2, bitflags 1.3.2, bitflags 2.13.2, block-buffer 0.10.4, bumpalo 3.20.4, bzip2 0.6.1, cc 1.13.0, cef 158.1.1+158.0.7, cef-dll-sys 158.1.1+158.0.7, cfg-if 1.0.5, chrono 0.4.45, clap 4.6.10, clap_builder 4.6.10, clap_derive 4.6.9, clap_lex 1.1.2, cmake 0.1.58, colorchoice 1.0.6, concurrent-queue 2.5.0, cookie 0.18.4, cookie_store 0.22.1, core-foundation 0.9.4, core-foundation-sys 0.8.7, core-graphics 0.23.2, core-graphics-types 0.1.3, coreaudio-rs 0.14.2, cpufeatures 0.2.17, crc32fast 1.5.6, crossbeam-utils 0.8.23, crypto-common 0.1.7, ctrlc 3.5.4, dasp_sample 0.11.0, deranged 0.5.9, digest 0.10.7, displaydoc 0.2.7, document-features 0.2.12, downcast-rs 1.2.1, download-cef 3.0.1, encode_unicode 1.0.0, equivalent 1.0.3, errno 0.3.15, fastrand 2.5.0, fdeflate 0.3.7, filetime 0.2.30, find-msvc-tools 0.1.17, fixedbitset 0.5.9, flate2 1.1.11, flume 0.12.0, foreign-types 0.5.0, foreign-types-macros 0.2.4, foreign-types-shared 0.3.1, form_urlencoded 1.2.3, fs-err 3.3.3, futures-channel 0.3.34, futures-core 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getrandom 0.2.17, getrandom 0.3.4, getrandom 0.4.3, gpu-allocator 0.28.0, half 2.7.1, hashbrown 0.15.5, hashbrown 0.16.1, hashbrown 0.17.2, heck 0.5.0, hermit-abi 0.3.9, hermit-abi 0.5.3, http 1.6.0, httparse 1.10.1, httpdate 1.0.3, iana-time-zone 0.1.65, iana-time-zone-haiku 0.1.2, idna 1.1.0, idna_adapter 1.2.2, image 0.25.10, indexmap 2.14.2, ipnet 2.12.3, is_terminal_polyfill 1.70.2, itoa 1.0.19, jni 0.22.4, jni-macros 0.22.4, jni-sys 0.3.1, jni-sys 0.4.1, jni-sys-macros 0.4.1, jobserver 0.1.35, js-sys 0.3.107, khronos-egl 6.0.0, libc 0.2.191, litrs 1.1.0, lock_api 0.4.14, log 0.4.35, mdns-sd 0.23.1, memmap2 0.9.12, mime 0.3.18, naga 31.0.1, naga-types 31.0.1, ndk 0.9.0, ndk-context 0.1.1, ndk-sys 0.6.0+11769913, num-conv 0.2.2, num-derive 0.4.2, num-traits 0.2.19, once_cell 1.21.4, once_cell_polyfill 1.70.2, parking_lot 0.12.5, parking_lot_core 0.9.12, pastey 0.2.3, percent-encoding 2.3.2, petgraph 0.8.3, pin-project 1.2.0, pin-project-internal 1.2.0, pin-project-lite 0.2.19, pkg-config 0.3.34, plain 0.2.3, png 0.17.16, png 0.18.1, polling 3.12.0, pollster 0.4.0, portable-atomic 1.15.0, portable-atomic-util 0.2.8, powerfmt 0.2.1, ppv-lite86 0.2.21, presser 0.3.1, proc-macro-crate 3.5.0, proc-macro2 1.0.107, profiling 1.0.18, qrcode 0.14.1, quote 1.0.47, rand 0.9.5, rand_chacha 0.9.0, rand_core 0.9.5, range-alloc 0.1.5, raw-window-metal 1.1.0, regex 1.13.2, regex-automata 0.4.19, regex-syntax 0.8.12, renderdoc-sys 1.1.0, reqwest 0.13.5, rustc-hash 1.1.0, rustc_version 0.4.1, rustls-pki-types 1.16.0, rustversion 1.0.23, scoped-tls 1.0.1, scopeguard 1.2.0, semver 1.0.28, serde 1.0.229, serde_bytes 0.11.19, serde_core 1.0.229, serde_derive 1.0.229, serde_json 1.0.156, serde_path_to_error 0.1.20, serde_urlencoded 0.7.1, sha1 0.10.7, shlex 2.0.1, simd_cesu8 1.2.0, simdutf8 0.1.5, smallvec 1.16.6, smol_str 0.2.2, socket2 0.6.5, stable_deref_trait 1.2.1, static_assertions 1.1.0, syn 2.0.119, syn 3.0.10, tar 0.4.47, thiserror 1.0.69, thiserror 2.0.21, thiserror-impl 1.0.69, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, toml_datetime 1.1.3+spec-1.1.0, toml_edit 0.25.21+spec-1.1.0, toml_parser 1.1.7+spec-1.1.0, ttf-parser 0.25.1, tungstenite 0.29.0, typenum 1.20.1, typeshare 1.0.5, typeshare-annotation 1.0.5, unicase 2.10.0, unicode-segmentation 1.13.3, unicode-width 0.2.3, ureq 3.6.0, ureq-proto 0.7.2, url 2.5.9, utf8-zero 0.8.1, utf8_iter 1.1.0, utf8parse 0.2.2, utf_types 1.0.0, version_check 0.9.5, wasm-bindgen 0.2.130, wasm-bindgen-futures 0.4.80, wasm-bindgen-macro 0.2.130, wasm-bindgen-macro-support 0.2.130, wasm-bindgen-shared 0.2.130, web-sys 0.3.107, web-time 1.1.0, wgpu 31.0.1, wgpu-core 31.0.1, wgpu-core-deps-apple 31.0.1, wgpu-core-deps-emscripten 31.0.1, wgpu-core-deps-linux-android-bsd 31.0.1, wgpu-core-deps-windows 31.0.1, wgpu-naga-bridge 31.0.1, wgpu-sync 31.0.1, wgpu-types 31.0.1, windows 0.62.2, windows-collections 0.3.2, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.60.2, windows-interface 0.59.3, windows-link 0.101.0, windows-link 0.2.1, windows-numerics 0.3.1, windows-result 0.4.1, windows-strings 0.5.1, windows-sys 0.101.0, windows-sys 0.48.0, windows-sys 0.52.0, windows-sys 0.59.0, windows-sys 0.61.2, windows-targets 0.48.5, windows-targets 0.52.6, windows-threading 0.2.1, windows_aarch64_gnullvm 0.48.5, windows_aarch64_gnullvm 0.52.6, windows_aarch64_msvc 0.48.5, windows_aarch64_msvc 0.52.6, windows_i686_gnu 0.48.5, windows_i686_gnu 0.52.6, windows_i686_gnullvm 0.52.6, windows_i686_msvc 0.48.5, windows_i686_msvc 0.52.6, windows_x86_64_gnu 0.48.5, windows_x86_64_gnu 0.52.6, windows_x86_64_gnullvm 0.48.5, windows_x86_64_gnullvm 0.52.6, windows_x86_64_msvc 0.48.5, windows_x86_64_msvc 0.52.6, x11rb 0.13.2, x11rb-protocol 0.13.2, xattr 1.7.0, zeroize 1.9.2

### MIT

alsa-sys 0.4.0, android-properties 0.2.2, axum 0.8.9, axum-core 0.5.6, block2 0.5.1, block2 0.6.2, bytes 1.12.2, calloop 0.13.0, calloop-wayland-source 0.3.0, cfg_aliases 0.2.2, combine 4.6.9, console 0.16.8, crunchy 0.2.4, data-encoding 2.11.1, dispatch 0.2.0, dlib 0.5.3, drm 0.14.1, drm 0.15.0, drm-ffi 0.9.1, drm-fourcc 2.2.0, drm-sys 0.8.1, generic-array 0.14.7, http-body 1.1.0, http-body-util 0.1.5, http-range-header 0.4.2, hyper 1.13.0, hyper-util 0.1.21, indicatif 0.18.6, input 0.9.1, input-sys 1.19.0, junction 2.1.0, libm 0.2.16, libredox 0.1.25, libudev-sys 0.1.4, mime_guess 2.0.5, mio 1.2.5, nix 0.32.0, objc-sys 0.3.5, objc2 0.5.3, objc2 0.6.5, objc2-app-kit 0.2.2, objc2-cloud-kit 0.2.2, objc2-contacts 0.2.2, objc2-core-data 0.2.2, objc2-core-image 0.2.2, objc2-core-location 0.2.2, objc2-encode 4.1.0, objc2-foundation 0.2.2, objc2-foundation 0.3.2, objc2-link-presentation 0.2.2, objc2-metal 0.2.2, objc2-quartz-core 0.2.2, objc2-symbols 0.2.2, objc2-ui-kit 0.2.2, objc2-uniform-type-identifiers 0.2.2, objc2-user-notifications 0.2.2, orbclient 0.3.55, ordered-float 5.5.1, quick-xml 0.41.0, redox_syscall 0.4.1, redox_syscall 0.5.18, redox_syscall 0.9.5, rmp 0.8.15, rmp-serde 1.3.1, sctk-adwaita 0.10.1, simd-adler32 0.3.10, slab 0.4.12, smithay-client-toolkit 0.19.2, socket-pktinfo 0.4.3, spin 0.9.9, strict-num 0.1.1, strsim 0.11.1, synstructure 0.14.0, tokio 1.54.1, tokio-macros 2.7.2, tokio-tungstenite 0.29.0, tokio-util 0.7.20, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.44, tracing-core 0.1.36, try-lock 0.2.5, udev 0.9.3, unit-prefix 0.5.2, want 0.3.2, wayland-backend 0.3.17, wayland-client 0.31.15, wayland-csd-frame 0.3.0, wayland-cursor 0.31.14, wayland-protocols 0.32.13, wayland-protocols-plasma 0.3.12, wayland-protocols-wlr 0.3.12, wayland-scanner 0.31.11, wayland-sys 0.31.11, winnow 1.0.5, x11-dl 2.21.0, xcursor 0.3.12, xkbcommon-dl 0.4.2, xml-rs 0.8.29, zmij 1.0.23

### MIT OR Apache-2.0 OR Zlib

bytemuck 1.25.2, bytemuck_derive 1.12.1, cursor-icon 1.2.0, dispatch2 0.3.1, glow 0.18.0, macro_rules_attribute 0.2.3, macro_rules_attribute-proc_macro 0.2.3, miniz_oxide 0.8.9, miniz_oxide 0.9.1, objc2-audio-toolbox 0.3.2, objc2-avf-audio 0.3.2, objc2-core-audio 0.3.2, objc2-core-audio-types 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-io-surface 0.3.2, objc2-metal 0.3.2, objc2-quartz-core 0.3.2, raw-window-handle 0.6.2, xkeysym 0.2.1, zune-core 0.5.4, zune-jpeg 0.5.15

### Unicode-3.0

icu_collections 2.4.0, icu_locale_core 2.4.0, icu_normalizer 2.4.0, icu_normalizer_data 2.4.0, icu_properties 2.4.0, icu_properties_data 2.4.0, icu_provider 2.4.0, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.5, writeable 0.6.4, yoke 0.8.4, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.9, zerovec-derive 0.11.7

### Apache-2.0

ab_glyph 0.2.32, ab_glyph_rasterizer 0.1.10, codespan-reporting 0.13.1, cpal 0.18.2, gethostname 1.1.0, gl_generator 0.14.0, glutin_wgl_sys 0.6.1, khronos_api 3.1.0, owned_ttf_parser 0.25.1, spirv 0.4.0+sdk-1.4.341.0, sync_wrapper 1.0.3, winit 0.30.13

### Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT

io-lifetimes 1.0.11, linux-raw-sys 0.12.1, linux-raw-sys 0.4.15, linux-raw-sys 0.9.4, rustix 0.38.44, rustix 1.1.6, wasi 0.11.1+wasi-snapshot-preview1, wasip2 1.0.4+wasi-0.2.12, wit-bindgen 0.57.1

### MIT OR Unlicense

aho-corasick 1.1.5, byteorder-lite 0.1.0, memchr 2.8.4, same-file 1.0.6, termcolor 1.4.1, walkdir 2.5.1, winapi-util 0.1.11

### BSD-3-Clause

sha1_smol 1.0.1, subtle 2.6.1, tiny-skia 0.11.4, tiny-skia-path 0.11.4

### ISC

libloading 0.8.9, libloading 0.9.1, rustls-webpki 0.103.17, untrusted 0.9.0

### Zlib

foldhash 0.1.5, foldhash 0.2.0, slotmap 1.1.1, zlib-rs 0.6.9

### MIT OR Apache-2.0 OR BSD-2-Clause

mach2 0.6.0, zerocopy 0.8.66, zerocopy-derive 0.8.66

### Apache-2.0 OR BSD-3-Clause

moxcms 0.8.1, pxfm 0.1.30

### MIT OR Apache-2.0 OR BSD-3-Clause

num_enum 0.7.6, num_enum_derive 0.7.6

### MIT OR Apache-2.0 OR LGPL-2.1-or-later

r-efi 5.3.0, r-efi 6.0.0

### (MIT OR Apache-2.0) AND Unicode-3.0

unicode-ident 1.0.27

### Apache-2.0 AND ISC

ring 0.17.14

### Apache-2.0 AND MIT

dpi 0.1.2

### Apache-2.0 OR BSL-1.0

ryu 1.0.23

### Apache-2.0 OR CC0-1.0 OR MIT-0

dunce 1.0.5

### BSD-2-Clause

arrayref 0.3.9

### CDLA-Permissive-2.0

webpki-roots 1.0.12

### ISC AND (Apache-2.0 OR ISC)

aws-lc-rs 1.20.0

### ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)

aws-lc-sys 0.48.0

### MIT AND BSD-3-Clause

matchit 0.8.4

### MIT OR Apache-2.0 OR 0BSD

adler2 2.0.1

### MIT OR Apache-2.0 OR ISC

rustls 0.23.49

### MIT OR BSD-3-Clause

if-addrs 0.15.0

### bzip2-1.0.6

libbz2-rs-sys 0.2.8

## Go modules

Compiled into `backend` and `web/server`. Each module's source carries its
license text.

| Module | Version | License |
| --- | --- | --- |
| github.com/DEADBA5E/L1NK | v0.0.0-20261202060541-857b76a965b0 | MIT |
| github.com/cockroachdb/errors | v1.14.0 | Apache-2.0 |
| github.com/cockroachdb/logtags | v0.0.0-20230118201751-21c54148d20b | Apache-2.0 |
| github.com/cockroachdb/redact | v1.1.5 | Apache-2.0 |
| github.com/coder/websocket | v1.8.17 | ISC |
| github.com/doors-dev/doors | v0.19.5 | Apache-2.0 |
| github.com/doors-dev/gox | v0.4.0 | MIT |
| github.com/evanw/esbuild | v0.28.0 | MIT |
| github.com/gammazero/deque | v1.2.1 | MIT |
| github.com/getsentry/sentry-go | v0.46.0 | MIT |
| github.com/go-playground/form/v4 | v4.3.0 | MIT |
| github.com/gogo/protobuf | v1.3.2 | BSD-3-Clause |
| github.com/kr/pretty | v0.3.1 | MIT |
| github.com/kr/text | v0.2.0 | MIT |
| github.com/mr-tron/base58 | v1.3.0 | MIT |
| github.com/pkg/errors | v0.9.1 | BSD-2-Clause |
| github.com/rogpeppe/go-internal | v1.15.0 | BSD-3-Clause |
| github.com/tdewolff/minify/v2 | v2.24.13 | MIT |
| github.com/tdewolff/parse/v2 | v2.8.13 | MIT |
| github.com/tommyo123/mtag | v1.0.2 | MIT |
| github.com/zeebo/xxh3 | v1.1.0 | BSD-2-Clause |
| golang.org/x/sys | v0.50.0 | BSD-3-Clause |
| golang.org/x/text | v0.44.0 | BSD-3-Clause |
| rsc.io/qr | v0.2.0 | BSD-3-Clause |

## JavaScript packages

Bundled into the web HUD and site. Each package carries its license text.

| Package | Version | License |
| --- | --- | --- |
| @msgpack/msgpack | 3.1.3 | ISC |
| @fontsource-variable/inter | 5.3.2 | OFL-1.1 |
| @fontsource-variable/unbounded | 5.3.1 | OFL-1.1 |

The Inter and Unbounded typefaces are licensed under the SIL Open Font License
1.1, included with each `@fontsource-variable` package.

## MilkDrop presets

Presets are not covered by V1Z's license. Each preset belongs to its author.

These presets are included in `web/site/public/presets` and served by the
site:

- Flexi + Geiss - I dont know how to call this mashup
- Flexi, AdamFx, Geiss and Rovastar - tokamak TNG [synergy mix]
- LuxXx - Play v3 (the war within all of us)
- Rovastar - Explosive Minds - mash0000 - her thoughts felt like peanut butter up my nose aa
- Royal - Mashup (461)
- cope - nibbler in an oil spill - neoronal filtering to make sense of maximal coomplexity
- suksma - gammaantilattice --- Isosceles edit

`web/site/public/milkdrop/textures/lichen.jpg` is a texture from the Cream of
the Crop collection, loaded by one of those presets.

The reference images in `crates/milkdrop/tests/reference` and
`docs/pipeline.gif` are frames rendered from presets by their authors. The GIF
shows "cope - the drain to heaven".

Other presets are not in this repository. V1Z downloads the Cream of the Crop
collection, compiled by Jason Fletcher, from its published location at run
time.
