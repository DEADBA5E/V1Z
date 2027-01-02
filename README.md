# V1Z

Audio reactive visuals for DJs with Web / Mac / Linux / Windows apps.

![One MilkDrop frame, stage by stage](docs/pipeline.gif)

*Each tile is a stage of one frame, captured from the GPU. The preset is
"cope - the drain to heaven" (Cream of the Crop). The audio is The Rapture,
"Sister Saviour (Blackstrobe Remix)", from
[The WIRED CD](https://archive.org/details/The_WIRED_CD_Rip_Sample_Mash_Share-2769)
([CC Sampling Plus NC 1.0](http://creativecommons.org/licenses/nc-sampling+/1.0/)).
`make pipeline-gif` regenerates the movie.*

## Motivation

MilkDrop presets are small programs written for Nullsoft's
MilkDrop 2 for Winamp on Windows. Reimplementations such as projectM get close,
but many presets drift from how their authors made them. V1Z runs the
original renderer and makes it portable. Presets then look the same
on Windows, Mac, Linux and a browser.

Visit [https://deadv1z.com](https://deadv1z.com) for demos and downloads.

## How it works

### GPU pipeline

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

#### Translators

MilkDrop still believes it's running on Windows with a Direct3D 9 graphics
card. Each of the four pieces is swapped for a stand-in that speaks the same
language on the outside. On Windows itself, the real Win32 stands in for its
shims, and the other three are swapped the same way:

| MilkDrop asks for | V1Z gives it |
| --- | --- |
| Win32 | Header and function shims that answer the handful of calls MilkDrop makes ([`cpp/compat`](crates/milkdrop/cpp/compat)) |
| A Direct3D 9 device | A fake device that draws nothing. It writes down every draw (which texture to draw into, blend mode, shader, vertices) and hands it to Rust ([`cpp/d3d9`](crates/milkdrop/cpp/d3d9)) |
| D3DX's HLSL compiler | vkd3d compiles HLSL to Direct3D bytecode, then to SPIR-V, and naga turns that into WGSL, the shader language wgpu speaks ([`cpp/d3dx`](crates/milkdrop/cpp/d3dx), [`src/wgsl.rs`](crates/milkdrop/src/wgsl.rs)) |
| ns-eel2 | projectm-eval, a portable evaluator for the same expression language |

On the other side, Rust replays the recorded draws with
[wgpu](https://wgpu.rs) ([`src/gpu.rs`](crates/milkdrop/src/gpu.rs)). wgpu is
one graphics API that runs on each platform's native one. Preset shaders are
translated once, on a background thread, when a preset loads. Each frame's
draws go to the GPU as one batch, and the app copies MilkDrop's finished image
to the window, projector or canvas.

```mermaid
flowchart LR
  MD["MilkDrop 2 source<br/>(Direct3D 9)"]
  MD --> TR["Translators:<br/>Win32<br/>Direct3D 9<br/>HLSL → WGSL<br/>EEL evaluator"]
  TR --> WG["wgpu portable GPU API"]
  WG --> MAC["Mac (Metal)"]
  WG --> LIN["Linux (Vulkan)"]
  WG --> WEB["Browser (WebGPU WASM)"]
  WG --> WIN["Windows (Vulkan)"]
```

### Audio/visual pipeline

The movie at the top shows one frame. MilkDrop never draws it from scratch. It takes **last frame**, moves it a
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

### macOS

macOS with [Homebrew](https://brew.sh) and [Rust](https://rustup.rs):

```sh
brew install vulkan-headers ffmpeg node
make web-deps   # llvm, wasi, spirv-headers, bison, flex (Homebrew; wasi-sdk on Linux), wasm-bindgen, and patched vkd3d 2.2 source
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
make v1z-app             # target/release/V1Z.app: open it from Finder, or copy it to another Mac
make check               # lint and test the Rust crates and the web pages, as CI does
make site-dev            # the browser build (WebAssembly + WebGPU) on the landing page
make site-serve          # the site and /play, with every Cream of the Crop preset, on :8000
make site-deploy         # deadv1z.exe.xyz fetches the pushed branch, builds and installs the site
make pipeline-gif        # regenerate docs/pipeline.gif
make nuc-rs              # sync to the Linux projector box, build there and run
```

Pick the audio source under Audio in the HUD: the DEADCA7 recorder (macOS,
Linux; the default), system audio (macOS, Windows) or any input device.
`--audio-device DJM` starts on the first input whose name contains "DJM", and
switches to it when it appears if it isn't connected yet. On Linux, input
capture builds against ALSA, so install its headers first
(`sudo apt install libasound2-dev`).

Without sound from that source, V1Z makes its own from Pro DJ Link: a kick, snare
and hats on the master deck's beat, as loud as the lows, mids and highs of its
waveform at that point in the track. It hears breakdowns and drops, but not single
drum hits. Without players it uses a test pulse.

V1Z shows what each deck is playing, with its cover. It follows a
[L1NK](https://github.com/DEADBA5E/L1NK) watcher on the network, or a given one
with `--link HOST:PORT`. If there is none it runs the `l1nk` next to it, which
joins Pro DJ Link once it hears a player and shares the feed on port 8791
(`make v1z-rs` builds it, and needs [Go](https://go.dev)). Use
`--link-mode rekordbox` for an OMNIS-DUO, and `--no-listen` when rekordbox runs
on the same computer, since both need the same ports.

Autopilot (the button in the HUD, or `--autopilot`) plays the visuals from the
track's cue points: when the master deck reaches a memory or hot cue, V1Z
switches the preset and changes the visuals' opacity, the artwork's opacity and
the warp. Turning it off brings back your own settings. On a track without cue
points, or with only cues named after a bar ("bar 16"), V1Z finds the drops and
breakdowns in its waveform, and changes after 64 bars without one. It needs a
beat grid. /play has it too, and runs the same rules, from `crates/autopilot`.

Cuts are animations drawn over the visuals in time with the track, on Android TV
and in /play: 45 by csquared, 13 lasers, 7 ported from
[deadsh0w](https://github.com/DEADBA5E/deadsh0w), and rings. Browse them with the Cuts button in the
HUD, on the projector or a phone, and fade them with the Cuts slider. In /play, C
opens the browser and V plays another. Autopilot plays a random one with each
preset. They read the track's beats, cues and waveform from the deck; without a
deck they follow the sound, at 120 BPM.

Cuts take their colors from the cover, or from the palette you pick, as the lights
do. The Grade slider sets how much: at 0, every cut but the lasers keeps its own
colors. A black and white cover gives white and amber.

The lasers are thin beams for a projector in a room with fog: a dot makes a beam,
a line makes a sheet of light, and a ring makes a tunnel. They are drawn over the
visuals. Laser line is a single line on black, which hides the visuals while it
plays: it crosses the screen on every beat, faster for two bars after a cue point,
and rests in the middle when the bass drops out.

Each cut is one file in `ui/cuts`, with a picture in `ui/cuts/thumbs`, and
both apps play whatever is there. A laser is one function:

```ts
import { laser } from "../src/cuts/laser";

export default laser(({ aspect, beat, bass, colors, line }) => {
  const y = Math.sin(beat / 4) * bass;
  line([-aspect, y], [aspect, y], colors[0]);
});
```

`sketch` does the same for a 2D canvas, and any other cut implements `Cut`, in
`web/ui/src/cuts/cut.ts`. A cut light enough to draw at 60 fps on Android TV can ask
for it with `fps`. To bring csquared's up to date, run `npm run cuts -- <sync-the-cuts>/public` in `web/hud`.

In /play, the phone button (or R) shows a QR code. Scanning it opens
/remote on the phone, which controls that screen through a private room the
site server relays. The room lasts while the page is open, and survives a
reload.

/play can also follow the decks through [L1NK](https://github.com/DEADBA5E/L1NK):
it shows the track on air, blends its cover into the visuals and colors them to
match, and switches presets when the track changes. Run
`l1nk serve -watch :8791 ~/Music` and open http://localhost:8791/play, or open
https://deadv1z.com/play on the computer running L1NK and press the link button
(or D). `?link=studio.local:8791` follows L1NK on another computer. The visuals
still listen to the audio source you pick.

`site-dev` relays through the server at `V1Z_SERVER`.

### Windows

Windows 11 with [Git](https://git-scm.com), [Node](https://nodejs.org),
[Rust](https://rustup.rs) and
[Visual Studio Build Tools](https://aka.ms/vs/17/release/vs_BuildTools.exe),
with the "Desktop development with C++" workload and "C++ Clang tools for
Windows". The build finds that clang on its own; set `CLANG` to use another.
Vulkan comes with the GPU driver.

Fetch flex/bison, the SPIR-V headers and the patched vkd3d 2.2 source into
`%USERPROFILE%\src\V1Z-deps`, once:

```powershell
powershell -ExecutionPolicy Bypass -File crates\milkdrop\deps.ps1
```

Then, from the repo:

```powershell
cd web\hud; npm ci; npm run build; cd ..\..   # the HUD, embedded in the app
cargo build --release -p v1z
$env:CGO_ENABLED = 0; $env:GOBIN = "$PWD\target\release"   # the now-playing listener, needs Go
go install github.com/DEADBA5E/L1NK/cmd/l1nk@v0.0.0-20261228191947-d1c65a388544
target\release\v1z.exe --fullscreen          # presets from %APPDATA%\DEADCA7\CreamOfTheCrop\Presets
$env:MILKDROP_PRESETS = "$env:APPDATA\DEADCA7\CreamOfTheCrop\Presets"; cargo test --release -p milkdrop
```

`--fullscreen` takes a monitor index, for a projector on a second output.
Audio starts on a loopback of whatever the PC is playing; pick another source
in the HUD, or start on an input with `--audio-device`. For the phone remote,
allow V1Z through Windows Firewall on private networks; Windows asks on the
first run.

From the Mac, `make win-rs` syncs to `nuc-win`, builds there and starts V1Z on
its desktop. SSH sessions can't open windows, so it starts V1Z through a
scheduled task in the signed-in session. `make win-stop` closes it.

### iPhone

The same app as on an Android phone: the tracker, the live picture, the
microphone, the remote on port 1337 and the H.264 stream.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim wasm32-unknown-unknown
open apple/ios/V1Z.xcodeproj              # run it on a simulator
cd apple/ios && xcodebuild -scheme V1Z -configuration Release -destination generic/platform=iOS -allowProvisioningUpdates V1Z_TEAM=<team id>
```

It needs what the Android build does, less Java and the Android SDK. The app
ships the small preset set; add `PRESETS=<dir> TEXTURES=<dir>` to that last
command for another.

### Android

One app for a phone and for a projector or TV. A phone shows the tracker on its
own screen and sends the picture to whatever is plugged in (HDMI, a cast) and to
a WebRTC stream; a device with no touchscreen (a Nebula) shows the picture on
its own screen. Decks, tracks, waveforms and cues are read from Pro DJ Link by
`crates/prodjlink`, with no watcher to run.

| | |
| --- | --- |
| `http://DROID:1337/tracker` | the tracker in a browser: decks, waveform, the cue lanes, the drawers |
| `http://DROID:1337/play` | the drawers alone: mix, scenes, cuts, input, QR, stream |
| `http://DROID:1337/dig` | the library of scenes and cuts |
| `http://DROID:1338/sh0w` | the picture as a web page |
| `http://DROID:1338/live/` | the same, at the path a MediaMTX reader expects (any word works; `/WORD/whep` is the WHEP endpoint); port 8889, MediaMTX's own, answers too |

Scenes are MilkDrop presets, WGSL fragment shaders (`android/scenes`, one file a
scene) and scenes written in Rust (`crates/scenes/src/kernel`). `sh
android/harness.sh` draws every native scene and every cut headless and checks
them, on any machine with a GPU and Chrome.

Built from macOS with the `vkd3d` source and tools that `make web-deps` fetches,
esbuild, Java, wasm-bindgen 0.2.131 and the Android SDK (platform 34,
build-tools 34.0.0, NDK 27.2.12479018):

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi wasm32-unknown-unknown
export SPIRV_INCLUDE=$(brew --prefix)/include
sh android/build.sh                       # a phone: target/android/V1Z.apk (arm64)
ABI=armeabi-v7a sh android/build.sh       # a Nebula projector (32-bit ARM)
adb install -r target/android/V1Z.apk
sh android/presets.sh                     # the whole preset library, onto the device
```

The tracker's decks end with DEVICE, the droid's own source for when no deck
is playing: CLOCK (a tempo, with a generator, curve and drive so cuts and
lights still move) or MIC (the microphone as a live tape under a grid). Tap it
for its page. AUTOPILOT in the mix drawer changes scenes and cuts on its own,
on phrases when there is a beat and on a timer when there is none, from a
small taste model it keeps (`crates/droid/src/pilot.rs`). CO-PILOT changes
nothing on air: it writes cues ahead of the playhead, drawn with their own
outline, to move, edit or delete like any cue.

On a remote, left and right change the scene, up and down change the HUD, and
OK holds the current scene. The QR code opens the tracker on a phone.
ID in the controls replaces the code with the cover, artist and title of each track on air.
Presets that can't keep 60 fps run at 30. Ones that can't keep 30 are drawn at a
lower resolution, and skipped from then on if that isn't enough.

#### Lights

Plug an Enttec Open DMX USB into the TV and allow V1Z to use it. It drives a
14-channel light (beams, RGB par, UV, magic ball, strobe) at address 1, set to
`A001` in its menu. The light takes its colors from the cover, or the palette
picked in the HUD, and pulses with the master deck. In Autopilot, each new preset
brings a new lighting scene. The HUD has a switch, a dimmer and the strobe, which
stays off until you turn it on. The dimmer only dims the par; the beams, UV and
ball are on or off.
