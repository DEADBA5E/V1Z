# V1Z and the hive

V1Z is **one** repo that lives in the hive. There is no "hive V1Z and GitHub
V1Z": `github.com/DEADBA5E/V1Z` is a mirror remote of the same main, nothing
more.

- **The hive is the source of truth.** main lives on hq and takes merges through
  `hive mq` only, gated on the repo's platforms (linux and mac).
- **GitHub is a peer remote**, kept at hq's main by `scripts/mirror-github.sh`
  (a recurring task that fast-forwards GitHub's main to hq's). It is read for
  collaborators and the public; a branch pushed there comes back through the
  mirror as a branch and merges through `hive mq` like any change. Nothing is
  merged on GitHub.
- **The build runs in the hive.** The gate is `sh test.sh` (`make check`), run by
  mq; the deploy is `sh hive/build.sh`, run on the build box (the Mac that
  signs, `studio`). GitHub's CI is not the build.
- A checkout can carry both remotes of the one repo — `origin` (hq) and
  `github` — the same commits, `origin` the truth.
- The Android app builds with `sh android/build.sh`; the iPhone app with
  `apple/ios/ship.sh` (needs the rustup targets `aarch64-apple-ios` and
  `wasm32-unknown-unknown`, `wasm-bindgen` 0.2.131, `esbuild`, and
  `~/build/v1z-deps` holding the patched vkd3d source and SPIR-V headers).
