#!/bin/sh
# The tracker for a browser: crates/trackweb to wasm, with its glue and page,
# into target/trackweb/dist, which the droid app embeds and serves at /tracker.
# Needs the wasm32-unknown-unknown target and wasm-bindgen 0.2.131 on PATH
# (once: rustup target add wasm32-unknown-unknown; cargo install
# wasm-bindgen-cli --version 0.2.131 --locked). Fetches nothing but crates.
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
out="$repo/target/trackweb"
cargo build --profile trackweb --target wasm32-unknown-unknown --manifest-path "$repo/Cargo.toml" -p trackweb
rm -rf "$out/dist.new" && mkdir -p "$out/dist.new"
wasm-bindgen --target web --no-typescript --out-dir "$out/dist.new" "$repo/target/wasm32-unknown-unknown/trackweb/trackweb.wasm"
cp "$repo/crates/trackweb/index.html" "$out/dist.new/"
cp "$repo/crates/trackweb/manager.html" "$out/dist.new/"
rm -rf "$out/dist" && mv "$out/dist.new" "$out/dist"
