#!/bin/sh
# v1z gate (ported from deadsh0w's): the repo kit's files exist, the descriptor
# (repo.json) names its scripts, and the pure crates + Go backend are tested.
#
# The engine crates (milkdrop, show, stage, v1z) build against vkd3d, whose
# source hive/engine-deps.sh finds or makes once; they are compiled and tested
# here too, so a change that breaks them never reaches main (the desktop app,
# v1z, where its system libraries are: the Mac). The platform crates
# (android, apple, web, trackweb) are gated on their own hosts. rustfmt and clippy -D warnings
# are not yet enforced here: the v1z tree is not formatted to them, and a
# reformat is its own change, not a gate.
set -e
cd "$(dirname "$0")" || exit 1

for f in README.md AGENTS.md repo.json validate.json public/index.html \
  Cargo.toml go.work Makefile; do
  [ -e "$f" ] || { echo "missing $f" >&2; exit 1; }
done
for k in name about platforms queue host public scripts test merge check build validate; do
  grep -q "\"$k\"" repo.json || { echo "repo.json has no $k" >&2; exit 1; }
done

# The entitlements (multicast, the app group shared with DEADSTREAM) are wired by
# ship.sh alone: it reads the provisioning profile and passes CODE_SIGN_ENTITLEMENTS
# with each one the profile grants, and no other. A hardcoded setting in the Xcode project signs the app with an
# entitlement the profile may lack, and the App Store archive fails on the Mac.
if grep -q CODE_SIGN_ENTITLEMENTS apple/ios/V1Z.xcodeproj/project.pbxproj; then
  echo "apple/ios/V1Z.xcodeproj hardcodes CODE_SIGN_ENTITLEMENTS; ship.sh decides it from the profile" >&2
  exit 1
fi

# ship.sh remakes the build keychain when its password no longer opens it: a
# keychain on disk whose password the studio blob no longer held failed the
# iPhone build with "could not unlock the build keychain". The gate fails when
# ship.sh still dies on that unlock instead of making the keychain anew.
if grep -q 'die "could not unlock the build keychain' apple/ios/ship.sh; then
  echo "apple/ios/ship.sh dies when the build keychain won't unlock; make it anew from the blob's materials" >&2
  exit 1
fi

# A linux host with no GPU draws the wgpu tests with mesa's software Vulkan
# (lavapipe), fetched with nix when no Vulkan driver is set up. Slower, and
# still a fair judge: the same machine, the same run.
if [ "$(uname -s)" = Linux ] && [ -z "${VK_ICD_FILENAMES:-}${VK_DRIVER_FILES:-}" ] \
  && ! ls /usr/share/vulkan/icd.d/*.json /etc/vulkan/icd.d/*.json >/dev/null 2>&1 \
  && command -v nix >/dev/null 2>&1; then
  mesa="$(nix build --no-link --print-out-paths nixpkgs#mesa 2>/dev/null | head -1)"
  loader="$(nix build --no-link --print-out-paths nixpkgs#vulkan-loader 2>/dev/null | head -1)"
  icd="$(ls "$mesa"/share/vulkan/icd.d/lvp_icd.*.json 2>/dev/null | head -1)"
  if [ -n "$icd" ] && [ -n "$loader" ]; then
    export VK_ICD_FILENAMES="$icd"
    export LD_LIBRARY_PATH="$loader/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  fi
fi

# rustup's cargo ahead of Homebrew's: the gate runs the first cargo/rustc on
# PATH, and a Mac with Homebrew's rust has an older one there. The workspace's
# crates need a rustc newer than Homebrew's 1.88 (egui 0.38 needs 1.95), and the
# repo's own build already puts rustup first (apple/ios/ship.sh); match it.
if [ -x "$HOME/.cargo/bin/cargo" ] && [ -x "$HOME/.cargo/bin/rustc" ]; then
  PATH="$HOME/.cargo/bin:$PATH"
  export PATH
fi

# On a TV, leaving V1Z quits it: left running it kept half the memory and a core
# while another app was up. No test here runs Android, so the gate reads for it.
if ! grep -A12 'void onStop' android/java/com/deadv1z/tv/MainActivity.java | grep -q finishAndRemoveTask; then
  echo "MainActivity.onStop no longer quits V1Z on a TV" >&2
  exit 1
fi

# The patched graphics library: without this a software video encoder's surface
# panics with "min > max" and takes the show down. An update that drops the patch
# builds and tests clean, so the gate reads for it too.
if ! grep -q 'min_image_count.max(1)' third_party/wgpu-hal/src/vulkan/swapchain/native.rs; then
  echo "third_party/wgpu-hal lost its swapchain patch (third_party/wgpu-hal.patch)" >&2
  exit 1
fi

gate='set -e
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0
PURE="autopilot dmx droid hud hudlayer mix pack prodjlink render scene scenes tracker whep"
cargo test $(for c in $PURE; do printf " -p %s" "$c"; done)
if command -v node >/dev/null 2>&1; then node --test crates/trackweb/trace.test.mjs; else echo "gate: the PNG page is not judged here: no node"; fi
(cd backend && go vet ./... && go test ./...)
ENGINE="milkdrop show stage"
# ! v1z is the desktop app: on linux it links ALSA, which a build box may lack.
if [ "$(uname -s)" != Linux ] || pkg-config --exists alsa 2>/dev/null; then
  ENGINE="$ENGINE v1z"
else
  echo "gate: v1z (the desktop app) is not judged here: no ALSA development files"
fi
deps=$(sh hive/engine-deps.sh)
eval "$deps"
export VKD3D_STATIC=1
cargo test $(for c in $ENGINE; do printf " -p %s" "$c"; done) --lib --bins
cargo test -p milkdrop --test textures --test listen'

# What the gate runs with: the host's own tools when it has them all, else the
# missing ones from nix. flex and bison are only run the once the vkd3d source
# is made.
need=
for t in cargo rustc go make cc clang flex bison git curl patch xz; do
  command -v "$t" >/dev/null 2>&1 || need="$need $t"
done
if [ -z "$need" ]; then
  sh -c "$gate"
elif command -v nix >/dev/null 2>&1; then
  pkgs=
  for t in $need; do
    case $t in
      make) pkgs="$pkgs nixpkgs#gnumake" ;;
      cc) pkgs="$pkgs nixpkgs#gcc" ;;
      patch) pkgs="$pkgs nixpkgs#gnupatch" ;;
      *) pkgs="$pkgs nixpkgs#$t" ;;
    esac
  done
  # shellcheck disable=SC2086
  nix shell $pkgs -c sh -c "$gate"
else
  echo "the gate needs$need, and there is no nix to fetch them" >&2
  exit 1
fi

echo ok
