# V1Z

Audio reactive visuals for DJs with Web / Mac / Linux / Windows apps.

## Motivation

MilkDrop presets are small programs written for Nullsoft's
MilkDrop 2 for Winamp on Windows. Reimplementations such as projectM get close,
but many presets drift from how their authors made them. V1Z runs the
original renderer and makes it portable. Presets then look the same
on Windows, Mac, Linux and a browser.

## GPU Pipeline

### Overview

MilkDrop 2 shipped as a Winamp plugin, `vis_milk2.dll`. It is C++ written
for Windows, and it leans on four Windows-only pieces:

1. **Win32**, for files, timers and windows.
2. **Direct3D 9**, to draw.
3. **D3DX**, Microsoft's compiler for the HLSL shaders inside presets.
4. **ns-eel2**, a compiler that turns preset equations into x86 machine code.

Nullsoft published the source under a BSD licence. V1Z compiles that source
([`third_party/milkdrop2/vis_milk2`](third_party/milkdrop2/vis_milk2)) with
clang, with small patches so it builds outside Microsoft's compiler. The
renderer's logic is untouched.

### Translators

MilkDrop still believes it's running on Windows with a Direct3D 9 graphics
card. Each of the four pieces is swapped for a stand-in that speaks the same
language on the outside:

| MilkDrop asks for | V1Z gives it |
| --- | --- |
| Win32 | Header and function shims that answer the handful of calls MilkDrop makes ([`cpp/compat`](crates/milkdrop/cpp/compat)) |
| A Direct3D 9 device | A fake device that draws nothing. It writes down every draw (which texture to draw into, blend mode, shader, vertices) and hands it to Rust ([`cpp/d3d9`](crates/milkdrop/cpp/d3d9)) |
| D3DX's HLSL compiler | vkd3d compiles HLSL to Direct3D bytecode, then to SPIR-V, and naga turns that into WGSL, the shader language wgpu speaks ([`cpp/d3dx`](crates/milkdrop/cpp/d3dx), [`src/wgsl.rs`](crates/milkdrop/src/wgsl.rs)) |
| ns-eel2 | projectm-eval, a portable evaluator for the same expression language |

On the other side, Rust replays the recorded draws with
[wgpu](https://wgpu.rs) ([`src/gpu.rs`](crates/milkdrop/src/gpu.rs)). wgpu is
one graphics API that runs on each platform's native one:

```mermaid
flowchart LR
  MD["MilkDrop 2 source<br/>(Direct3D 9)"]
  MD --> TR["Translators<br/>Win32<br/>Direct3D 9<br/>HLSL → WGSL<br/>EEL evaluator"]
  TR --> WG["wgpu portable GPU API"]
  WG --> MAC["Mac (Metal)"]
  WG --> LIN["Linux (Vulkan)"]
  WG --> WEB["Browser (WebGPU WASM)"]
  WG -.-> WIN["Windows (Vulkan TODO)"]
```

### Drawing a frame

Take the warp pass, which moves last frame's image along the warp mesh:

1. MilkDrop sets its warp shader, points at last frame's texture, and calls
   `DrawPrimitiveUP(D3DPT_TRIANGLELIST, …)`, just as it would on Windows.
2. The fake device copies the vertices and current state into a draw record
   and calls into Rust.
3. Rust looks up a wgpu pipeline for that combination of shader, blend mode
   and vertex layout, building it on first use. The shader itself was
   translated to WGSL on a background thread when the preset loaded.
   Fixed-function state from presets without shaders becomes generated WGSL
   too.
4. The vertices go into a shared buffer and the draw is added to a render pass
   targeting the same texture MilkDrop asked for.
5. When MilkDrop presents the frame, the whole batch is submitted to the GPU.
   The app then copies MilkDrop's backbuffer to the window, projector or
   canvas.

## Audio/Visual Pipeline

![One MilkDrop frame, stage by stage](docs/pipeline.gif)

*Each tile is a stage of one frame, captured from the GPU. The preset is
"cope - the drain to heaven" (Cream of the Crop). The audio is The Rapture,
"Sister Saviour (Blackstrobe Remix)", from
[The WIRED CD](https://archive.org/details/The_WIRED_CD_Rip_Sample_Mash_Share-2769)
([CC Sampling Plus NC 1.0](http://creativecommons.org/licenses/nc-sampling+/1.0/)).
`make pipeline-gif` regenerates the movie.*

MilkDrop never draws a frame from scratch. It takes **last frame**, moves it a
little, draws new things on top, and keeps the result for next time. Small
moves compound into tunnels, smears and trails.

1. **Audio.** The latest audio is split into `bass`, `mid` and `treb`, each
   relative to the song's recent average, so 1.0 is "normal".
2. **Equations and warp mesh.** The preset's per-frame code (`per_frame_N=`)
   turns audio and time into motion: `zoom`, `rot`, `warp`, `dx`/`dy` and so
   on. Its per-vertex code (`per_pixel_N=`) can vary that across a 48×36 grid.
   The arrows show where each grid point will sample last frame from.
3. **Warp pass.** Last frame is redrawn through that grid, optionally via the
   preset's warp shader (`warp_N=`). This is the feedback step, and the only
   stage that carries into next frame.
4. **Blur.** Up to three progressively blurrier copies, which the shaders can
   read.
5. **Shapes and waves.** Custom shapes (`shapecode_N`), custom waves
   (`wavecode_N`) and the main waveform are drawn on top. They feed back too,
   so they smear down the drain next frame.
6. **Composite.** The comp shader (`comp_N=`) styles the image for the screen,
   here adding a blurred glow. Nothing here feeds back.

**Switching presets** runs both presets for a few seconds and reveals the new
one through a random wipe, radial or plasma pattern, mixed per grid point.

## Development

macOS with [Homebrew](https://brew.sh) and [Rust](https://rustup.rs):

```sh
brew install vulkan-headers ffmpeg node
make web-deps   # llvm, wasi, spirv-headers, bison, flex, wasm-bindgen, and patched vkd3d 2.2 source
```

Build vkd3d's HLSL compiler from that patched source, once:

```sh
cd ~/src/V1Z-deps/vkd3d-dl/vkd3d-2.2
./configure --prefix=$HOME/src/V1Z-deps/prefix --disable-tests --disable-doxygen-doc \
  CPPFLAGS=-I$(brew --prefix)/include LDFLAGS=-L$(brew --prefix)/lib \
  BISON=$(brew --prefix bison)/bin/bison FLEX=$(brew --prefix flex)/bin/flex
make -j && make install
```

Then, from the repo:

```sh
make hud-web             # the HUD, embedded in the app
make v1z-rs              # target/release/v1z
target/release/v1z       # opens a window; presets from ~/Library/Application Support/DEADCA7/CreamOfTheCrop/Presets
VKD3D_PREFIX=~/src/V1Z-deps/prefix cargo test -p milkdrop   # 12 presets compared with native MilkDrop renders
make site-dev            # the browser build (WebAssembly + WebGPU) on the landing page
make pipeline-gif        # regenerate docs/pipeline.gif
make nuc-rs              # sync to the Linux projector box, build there and run
```
