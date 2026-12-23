# V1Z: how a MilkDrop frame is made

V1Z puts MilkDrop visuals on a projector for DJ sets. It runs the original
MilkDrop 2 renderer (`vis_milk2`, open-sourced by Nullsoft) unchanged in
spirit, on wgpu instead of Direct3D 9. This page explains what that renderer
does every frame.

![One MilkDrop frame, stage by stage](docs/pipeline.gif)

*The six tiles are the six stages below, captured from the GPU as one frame is
drawn. The preset is "cope - the drain to heaven" from Cream of the Crop. The
audio is The Rapture, "Sister Saviour (Blackstrobe Remix)", from
[The WIRED CD](https://archive.org/details/The_WIRED_CD_Rip_Sample_Mash_Share-2769)
([CC Sampling Plus NC 1.0](http://creativecommons.org/licenses/nc-sampling+/1.0/)).
`make pipeline-gif` regenerates the GIF.*

## The one idea: feedback

MilkDrop never draws a frame from scratch. Each frame it takes **the previous
frame**, moves it slightly (zoom, rotate, swirl), fades it a little, draws new
lines and shapes on top, and keeps the result for next time. Small per-frame
motions compound into the tunnels, smears and trails that make MilkDrop look
like MilkDrop.

Two full-size textures carry the loop. **VS0** holds last frame and **VS1**
receives this one; at the end of the frame they swap.

```mermaid
flowchart TD
  PCM([Audio PCM]) --> SND["1 · Sound analysis<br/>576-sample waveform · 512-bin spectrum<br/>bass · mid · treb, plus smoothed _att"]
  SND --> PF["Per-frame equations<br/>run once: zoom rot warp cx cy dx dy sx sy decay,<br/>wave colours, q1…q32"]
  PF --> PV["Per-vertex equations<br/>run at every point of a 48×36 mesh"]

  VS0[("VS0<br/>last frame")] --> WARP
  PV -->|"where each mesh point<br/>samples VS0"| WARP["3 · Warp pass<br/>draw the mesh, warp shader or fixed decay"]
  WARP --> VS1[("VS1")]
  VS1 --> BLUR["4 · Blur passes<br/>blur1 → blur2 → blur3, each smaller and softer"]
  VS1 --> DRAW["5 · Draw on top, into VS1<br/>custom shapes → custom waves → main wave → sprites"]
  DRAW --> COMP["6 · Composite pass<br/>comp shader or fixed gamma / echo / invert"]
  BLUR --> COMP
  COMP --> SCREEN([Screen])

  DRAW -. "swap: VS1 becomes next frame's VS0" .-> VS0
  BLUR -. "next frame's warp shader samples these" .-> WARP
```

The dashed arrows are the feedback. Everything the composite pass does goes to
the screen and is thrown away; it never comes back around.

## The frame, stage by stage

The numbers match the tiles in the GIF. The code is
`CPlugin::RenderFrame` in
[`milkdropfs.cpp`](third_party/milkdrop2/vis_milk2/milkdropfs.cpp).

### 1 · Sound analysis

Each frame MilkDrop takes the latest 576 samples of audio per channel, runs an
FFT, and boils it down to three bands: **`bass`**, **`mid`** and **`treb`**.
Each is relative to its own recent average, so `1.0` means "normal for this
song", `>1` is louder than usual. The bars in tile 1 show them against that
1.0 line. `bass_att`, `mid_att` and `treb_att` are slower, smoothed versions.
The raw waveform and spectrum are also kept for drawing waves.

### 2 · Equations, and the warp mesh

A preset is mostly small programs in MilkDrop's expression language (EEL):

- **Per-frame equations** run once per frame. They read the audio bands,
  `time`, `frame` and `fps`, and set the frame's motion: `zoom`, `rot`, `warp`,
  centre `cx`/`cy`, translation `dx`/`dy`, stretch `sx`/`sy`, `decay`, wave
  colours and more. They can also set `q1`…`q32`, which pass values on to
  everything that runs later: per-vertex code, shapes, waves and shaders.
- **Per-vertex equations** (called "per-pixel" in presets, though they aren't)
  run at each point of a 48×36 grid laid over the screen. Each point gets its
  position (`x`, `y`, `rad`, `ang`) and can override the motion variables just
  for itself, for example zooming more near the edges.

From those values MilkDrop works out, for every mesh point, **where in last
frame's image that point should sample from**. Tile 2 draws this field: a red
dot at each mesh point, and a white line (exaggerated) toward where it reads
from. This preset's field is just a slow rotation (`rot=0.02`, `zoom=0.9998`)
with no per-vertex code; most of its motion comes from the warp shader in
stage 3.

The GPU interpolates between mesh points, which is why the motion is smooth
even though the code ran at only ~1,800 points.

### 3 · Warp pass: last frame → this frame

The mesh is drawn into VS1 as a set of triangles textured with VS0, using
the moved coordinates. The result is last frame, pushed along the field.

- **Without a warp shader**, the colour is multiplied by `decay` (e.g. `0.98`)
  so old content fades out instead of saturating.
- **With a warp shader** (MilkDrop 2 presets, written in HLSL), the shader
  decides each pixel's colour. It gets `uv` (the warped coordinate),
  `uv_orig`, `sampler_main` (VS0), the blur textures, noise textures and the
  `q` variables, and does its own fading.

This preset's warp shader reads each pixel plus its blur, and uses that
brightness to zoom and shift where the pixel samples from. Bright areas
stretch away faster than dark ones, which gives the feathered streaks in the
GIF:

```hlsl
float3 rc = GetPixel(uv) + GetBlur1(uv);
uv = uv - float2(0, 1);
float2 ruv = 0.5 + (uv - 0.5) * (1 + (rc.y * 0.03));
ruv = frac(float2(ruv.x + pow(rc.x, 0), ruv.y + pow(rc.x, 0.005)));
ret = tex2D(sampler_main, float2(ruv.x, ruv.y)).xyz;
```

This is the only stage whose output comes back next frame. Anything a preset
wants to accumulate (trails, smears, colour drift) has to happen here, or be
drawn into VS1 in stage 5.

### 4 · Blur passes

VS1 is blurred into three smaller textures: **blur1** (¼ size), **blur2** (⅛)
and **blur3** (1/16). Each level is a horizontal pass into a scratch texture
and then a vertical pass. MilkDrop only runs as many levels as the preset's
shaders use; this preset uses two.

Two details matter:

- The blurs are taken **before** stage 5, so they don't contain this frame's
  waves and shapes.
- The composite pass sees this frame's blurs. A warp shader runs before the
  blur, so it sees **last frame's** blurs.

### 5 · Shapes and waves, drawn into VS1

New content goes on top of the warped image, in this order:

1. **Custom shapes**: up to four polygons, each with its own per-frame code and
   optionally many instances. They can be textured with last frame.
2. **Custom waves**: up to four, with per-point code that turns audio samples
   into lines or dots anywhere on screen.
3. **The main wave**: one of the built-in waveform styles (`nWaveMode`).
4. **Sprites and the song title**, when shown.

Because this is drawn into VS1, it all feeds back. The waveform along the top
of tile 5 shows up in next frame's tile 2 and gets carried down the drain.

### 6 · Composite pass: this frame → screen

Finally VS1 is drawn to the screen.

- **Without a comp shader**: fixed effects. Gamma, "video echo" (a second
  zoomed or flipped copy blended in), and brighten, darken, solarize or
  invert.
- **With a comp shader**: arbitrary HLSL with `sampler_main` (VS1) and the
  blurs. This preset just adds a glow:

  ```hlsl
  ret = tex2D(sampler_main, uv).xyz;
  ret += GetBlur2(uv);
  ```

Tile 6 is brighter than tile 5 for exactly that reason. Since nothing here
feeds back, comp shaders are where presets do things that would blow up if
compounded every frame: heavy colour grading, edge detection, kaleidoscopes.

Then VS0 and VS1 swap and the next frame starts.

## Switching presets: blending

During a transition MilkDrop runs **both** presets' equations every frame.

- **Simple values** like `decay`, wave colours and border colours are
  crossfaded.
- **Warp coordinates** are mixed per mesh point. Each point gets an alpha from
  a pattern picked at random when the blend starts: a directional wipe, a
  radial wipe (inside-out or outside-in) or a plasma cloud.
- **Warp and composite passes** are drawn twice, old preset then new, with
  that per-vertex alpha. The new preset spreads across the screen in the
  pattern's shape instead of fading in evenly.
- **If neither preset uses shaders**, the blended coordinates and values alone
  are enough, so there's only one pass.

## Anatomy of a `.milk` file

A preset is an INI-style text file. Each key feeds a stage:

| Keys | Stage | Runs |
| --- | --- | --- |
| `zoom=`, `rot=`, `warp=`, `fDecay=`, `nWaveMode=`, … | starting values | once, on load |
| `per_frame_init_N=` | 2 | once, on load |
| `per_frame_N=` | 2 | once per frame |
| `per_pixel_N=` | 2 | once per mesh point per frame |
| `warp_N=` (HLSL) | 3 | once per pixel |
| `shapecode_N_*`, `shape_N_per_frame*` | 5 | per shape, per instance |
| `wavecode_N_*`, `wave_N_per_point*` | 5 | per wave, per point |
| `comp_N=` (HLSL) | 6 | once per pixel |

## How V1Z runs it

MilkDrop 2 was written against Direct3D 9 on Windows. V1Z compiles its source
largely as-is and replaces what's underneath:

```mermaid
flowchart LR
  MD["vis_milk2 C++<br/>RenderFrame, presets"] -->|"IDirect3DDevice9 calls"| DEV["Fake D3D9 device<br/>crates/milkdrop/cpp/d3d9"]
  DEV -->|"md_gpu_draw / md_gpu_texture"| GPU["Draw replay on wgpu<br/>crates/milkdrop/src/gpu.rs"]
  GPU --> OUT([Metal · Vulkan · WebGPU])
  HLSL["Preset HLSL"] -->|"vkd3d"| BC["D3D9 bytecode"] -->|"vkd3d"| SPV["SPIR-V"] -->|"naga"| WGSL["WGSL<br/>src/wgsl.rs"]
  WGSL --> GPU
  EEL["EEL equations"] --> PE["projectm-eval"] --> MD
```

| Path | What |
| --- | --- |
| [`third_party/milkdrop2/vis_milk2`](third_party/milkdrop2/vis_milk2) | The original renderer; `RenderFrame` is in `milkdropfs.cpp` |
| [`crates/milkdrop/cpp/d3d9`](crates/milkdrop/cpp/d3d9) | Records each D3D9 draw (render target, blend state, shaders, vertices) and hands it to Rust |
| [`crates/milkdrop/cpp/d3dx`](crates/milkdrop/cpp/d3dx) | `D3DXCompileShader` and friends, backed by vkd3d |
| [`crates/milkdrop/src/gpu.rs`](crates/milkdrop/src/gpu.rs) | Turns those draws into wgpu render passes and pipelines |
| [`crates/milkdrop/src/wgsl.rs`](crates/milkdrop/src/wgsl.rs) | SPIR-V → WGSL, plus fixed-function stages as generated WGSL |
| [`crates/milkdrop/examples/md-stages.rs`](crates/milkdrop/examples/md-stages.rs) | Taps every render target as it finishes, which is how the GIF is made |

```sh
make pipeline-gif   # render docs/pipeline.gif (needs ffmpeg and the Cream of the Crop presets)
make v1z-rs         # build the visualizer
make help           # everything else
```
