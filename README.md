# V1Z

projectM visuals for DJ sets: a portable renderer backend (Linux and macOS) that
drives the projector, and a Mac app frontend that VJs it.

| Directory | What |
| --- | --- |
| `backend/` | `v1z`: Go + C++ (cgo) renderer and control API. Fullscreen on the nuc, windowed for development on a Mac. |
| `frontend/` | `V1Z.app`: SwiftUI remote with a local projectM cue monitor. |
| `third_party/projectm` | projectM, pinned submodule, built once as a static library for both. |

```
Mac: V1Z.app ──HTTP :8790──▶ nuc: v1z ──▶ projector (HDMI-A-2, weston)
  browse families/presets          projectM + artwork colour grading
  cue a preset locally             now-playing card + REC light
  program monitor (live frames)    auto-advance on the downbeat
                                   ▲            ▲             ▲
                    DEADCA7 onair (Pro DJ Link) │   recorder PCM (DJM-V10)
                                     L1NK/CDJ dbserver (artwork, title, artist)
```

## Backend (`backend/`)

One Go binary with a C++ renderer linked in via cgo:

- `render.cpp`: SDL2 + OpenGL 3.3 + projectM, fullscreen on the largest display.
  projectM renders into an FBO (at `-render-scale` of the display), then a
  grading pass pulls the frame toward a nine-colour palette extracted from the
  current track's artwork (ported from deadviz / DEADCA7), then the HUD.
- `onair.go`: follows DEADCA7 onair (`/api/events` SSE, plus a slow poll),
  fetches metadata and artwork from the source player's dbserver using
  [L1NK](https://github.com/DEADBA5E/L1NK)'s client, which works for L1NK,
  rekordbox and CDJ media alike.
- `audio.go`: reads the recorder's PCM fan-out (`pcm.sock`, s16le 48 kHz). With
  no V10 audio it synthesises a kick locked to the master tempo.
- `show.go`: rotation (scope, shuffle, interval, downbeat sync), history,
  favourites, and skipping presets the preset profiler flagged.
- `api.go`: the control API.

Dependencies: CMake, Ninja, Go, pkg-config, SDL2, SDL2_ttf, SDL2_image
(`brew install sdl2 sdl2_ttf sdl2_image` on a Mac; `libsdl2-dev libsdl2-ttf-dev
libsdl2-image-dev` on Ubuntu).

```sh
make backend       # build/v1z for this OS
make run-backend   # run it in a window (macOS or a Linux desktop)
make deploy        # rsync to the nuc, build, install the user unit, restart
```

The renderer (`render.go`, `render.cpp`) builds only with `-tags projectm`, which
`make backend` passes. Without the tag a stub renderer compiles instead, so
`god vet` and `god test` run anywhere without SDL or projectM.

On a Mac the defaults point at the Cream of the Crop pack in
`~/Library/Application Support/DEADCA7`; without onair or the recorder socket it
renders with no audio. `-help` lists every flag.

`backend/v1z.service` conflicts with `deadca7-visualizer-hdmi-a-2` and
`deadca7-kiosk-hdmi-a-2`, which it replaces. To roll back:

```sh
systemctl --user disable --now v1z
systemctl --user enable --now deadca7-visualizer-hdmi-a-2 deadca7-kiosk-hdmi-a-2
```

### API

| Method | Path | Body / result |
| --- | --- | --- |
| GET | `/api/state` | settings, current preset, track, palette, fps, audio |
| GET | `/api/presets` | every preset with profiling flags, p95 and rating |
| GET | `/api/snapshot.jpg?w=960` | the composited projector frame |
| GET | `/api/artwork` | current track artwork |
| POST | `/api/preset` | `{"path": "Reaction/Feedback/x.milk"}` |
| POST | `/api/next`, `/api/prev`, `/api/random` | |
| POST | `/api/settings` | any of `auto interval shuffle beatSync scope transition blackout hud skipProblems beatSensitivity grade gradeMode` (`"luma"` or `"hue"`) |
| POST | `/api/favorite` | `{"path": "...", "on": true}` |

POSTs must send `Content-Type: application/json` (with a body of `{}` when
there's nothing to send), which keeps other web pages from driving the
projector with simple cross-site requests.

`scope` is a family path (`"Reaction"`, `"Reaction/Feedback"`), `""` for
everything, or `"@favorites"`.

## Frontend (`frontend/`)

```sh
make run           # builds projectM (once), the app, and opens build/V1Z.app
```

Sidebar families (▶ cycles a family on the projector), a searchable preset list
with the nuc profiling flags, a **Cue** monitor that renders the selected preset
locally, and a **Program** monitor mirroring the projector. Double-click or
Return takes a preset live.

Keys: ←/→ preset · Space random · ↑/↓ family · Return take cue · B blackout ·
A auto-advance · H HUD · F favourite.

The cue monitor reads presets from
`~/Library/Application Support/DEADCA7/presets-cream-of-the-crop` (the same
Cream of the Crop pack the nuc uses); change it from the cue panel.

projectM is pinned as a submodule in `third_party/projectm` (master, for
`projectm_opengl_render_frame_fbo` and `projectm_set_frame_time`).

## Development

The Go code is checked with [god](https://github.com/DEADBA5E/C0DE), pinned as a
tool in `backend/go.mod`:

```sh
go install tool        # from the repo root; installs god
god hooks install      # git hooks; Claude Code and Codex pick up theirs from the repo
god fix && god vet     # analyzers and gofmt
god test -short        # fast tests; god test runs them all
god contract generate  # refresh backend/contract/tests.txt after adding tests
god review             # agent review of HEAD, required before pushing
god push               # push reviews, then the branch
```
