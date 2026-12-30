# V1Z and the hive

V1Z is one repo with one main, kept in two places: github.com/DEADBA5E/V1Z, where Noah Zoschke and
csquared merge, and the hive's `v1z`, which builds it. The two mains hold the same commits in the
same order with the same trees. Their ids differ: the hive's merge queue writes each commit it
takes again, with its own committer and a trailer.

- **A change reaches main on GitHub**: a branch pushed with `god push`, a pull request, its review
  and checks there, a squash merge. That holds for work a hive run makes too: the run pushes its
  branch and opens the pull request, or leaves the branch on hq for one who can.
- **Main comes to the hive** with `sh hive/sync.sh`, in a hive clone: GitHub's new commits go
  through `hive mq` one for one, so the hive's gate tests them on every platform.
  Run it on a hive host whose clone nobody edits by hand (wing2): the merge queue sets aside
  uncommitted work in the clone it is run from.
- **The hive's gate** (`sh hive/gate.sh`) refuses a tree GitHub's main never had, so the two
  cannot part.
- **The hive builds**: a push to the hive's main runs `sh hive/build.sh` on every build box. On
  the Mac that signs, the iPhone app goes to TestFlight (`apple/ios/ship.sh`). The Android app
  builds with `sh android/build.sh` on a Mac with the NDK.
- **A checkout carries two remotes**: `github`, where work is cut from and sent to, and `origin`,
  the hive's v1z, which the hive's tools read. Local `main` follows `github/main`, and a branch
  for a pull request is cut from `github/main`, never from the hive's main: the hive's commits
  have other ids, and a branch cut from them would carry all of main again into its pull request.
- **A hive run's work** starts from the hive's main, so before it is sent to GitHub its commits
  are picked onto `github/main` (`git cherry-pick`), then pushed with `god push`.

What the Mac build box needs for the iPhone app, once: the rustup targets `aarch64-apple-ios` and
`wasm32-unknown-unknown`, `wasm-bindgen` 0.2.131 (`cargo install wasm-bindgen-cli --version
0.2.131 --locked`), `esbuild` (brew), and `~/build/v1z-deps` holding the patched vkd3d source
(`vkd3d-dl/vkd3d-2.2`, made by the Makefile's rule) and the SPIR-V headers (`spirv-include`).
`hive/build.sh` points `VKD3D_SRC` and `SPIRV_INCLUDE` at them.

`sh test.sh` is the hive's test: the kit's files and the crates that build on any host.
