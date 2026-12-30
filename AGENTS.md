# V1Z

V1Z is the DEADGUILD renderer — one repo, one main. The hive (hq) is the source
of truth; `github.com/DEADBA5E/V1Z` is a mirror remote of the same main, kept in
step by `scripts/mirror-github.sh`. Merge through `hive mq` only; `sh test.sh`
is the gate; repo.json says the rest.

- Where work is made: ctx terms/operations.md (headless agents in worktrees,
  csquared in their own checkout, everything through `hive mq`).
- A branch pushed to GitHub is *not* a merge — it comes back in through the
  mirror as a change on a branch, gated and merged like any other. Don't push to
  `main`, here or on GitHub.
- The build runs in the hive: the gate (`make check`) on the repo's platforms,
  the deploy (`sh hive/build.sh`) on the build box.

## The crates

- `crates/milkdrop` — MilkDrop 2 rendered through wgpu (the engine, with the
  vkd3d and projectm-eval stand-ins in `third_party/`).
- `crates/render`, `crates/scene`, `crates/scenes`, `crates/v1z` — the renderer,
  the native scenes and cuts, and the app binary.
- `crates/tracker`, `crates/droid`, `crates/autopilot`, `crates/dmx`, `crates/hud`,
  `crates/hudlayer`, `crates/mix`, `crates/prodjlink`, `crates/show`,
  `crates/stage`, `crates/whep` — the tracker, the droid (Android), the pilots,
  the lights, the HUD, the mix, Pro DJ Link, the live show, and the stream.
- `crates/web` — the wasm build the browser app loads.
- `backend/`, `web/server` — the Go server; `web/hud`, `web/site` — the HUD and
  the `/play` + `/remote` web controller.

The check (`make check`) runs clippy and tests on the pure and engine crates and
the web tsc/vitest checks. `make check-engine` needs the vkd3d source
(`engine-deps`), which the Makefile builds.
