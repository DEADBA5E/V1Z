# V1Z and the hive

V1Z is one repo: github.com/DEADBA5E/V1Z, where Noah Zoschke and csquared both merge. The hive
(csquared's own machines) is its build side and holds no main of its own, only clones.

- **A change reaches main** by a pull request here: a branch pushed with `god push`, its review
  and checks, a squash merge.
- **The build box** (the Mac that signs, `studio`) keeps a mirror of this repo, `~/build/V1Z.git`
  (`git clone --mirror`), and a clone of that mirror, `~/build/v1z`. A recurring hive task there
  fetches the mirror and runs `sh hive/follow.sh` in the clone: when main has moved it runs
  `sh hive/build.sh`, and the iPhone app goes to TestFlight (`apple/ios/ship.sh`). A tree that is
  not main is only checked, never uploaded.
- **A checkout can carry two remotes** of the one repo: `origin`, GitHub, and `hive`, the build
  box's mirror (`studio:build/V1Z.git`), the same commits.
- The Android app builds with `sh android/build.sh` on a Mac with the NDK.

What the build box needs for the iPhone app, once: the rustup targets `aarch64-apple-ios` and
`wasm32-unknown-unknown`, `wasm-bindgen` 0.2.131 (`cargo install wasm-bindgen-cli --version
0.2.131 --locked`), `esbuild` (brew), and `~/build/v1z-deps` holding the patched vkd3d source
(`vkd3d-dl/vkd3d-2.2`, made by the Makefile's rule) and the SPIR-V headers (`spirv-include`).
`hive/build.sh` points `VKD3D_SRC` and `SPIRV_INCLUDE` at them.
