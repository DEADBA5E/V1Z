#!/bin/sh
# Build V1Z's HUD (the web /admin) into web/hud/dist with esbuild alone: no
# npm, no node_modules. The one runtime dependency (@msgpack/msgpack) is
# fetched as a pinned tarball from the registry and checked by sha256.
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
v1z="$repo"
hud="$v1z/web/hud"
cache="$repo/target/hud"
msgpack_version=3.1.3
msgpack_sha=1fef5cd691fbe3ea2695ca12c8c01a5c2c50e7014486d32037e0242c1c24bd36

command -v esbuild >/dev/null || { echo "esbuild is not on PATH (brew install esbuild)" >&2; exit 1; }

pkg="$cache/msgpack-$msgpack_version"
if [ ! -d "$pkg/package" ]; then
	mkdir -p "$pkg"
	curl -fsSL "https://registry.npmjs.org/@msgpack/msgpack/-/msgpack-$msgpack_version.tgz" -o "$pkg.tgz"
	got="$(shasum -a 256 "$pkg.tgz" | cut -d' ' -f1)"
	[ "$msgpack_sha" = "$got" ] || { echo "msgpack tarball sha256 is $got, not the pinned one" >&2; rm -rf "$pkg" "$pkg.tgz"; exit 1; }
	tar -xzf "$pkg.tgz" -C "$pkg"
fi

# The UI finds its cuts with vite-only globs. Build from a copy whose catalog
# names every cut file outright, so esbuild can bundle them (each cut its own
# chunk, loaded when it is picked).
work="$cache/tree"
ui="$work/web/ui"
cuts="$work/ui/cuts"
rm -rf "$work" "$hud/dist"
mkdir -p "$ui" "$work/ui" "$hud/dist/assets" "$hud/dist/cuts"
cp -R "$v1z/web/ui/src" "$ui/"
cp -R "$v1z/ui/cuts" "$work/ui/"
{
	# V1Z's own catalog, with each vite glob written out as the table it stands for
	grep -v 'import\.meta\.glob' "$v1z/web/ui/src/cuts/catalog.ts" | sed -n '/^import /p'
	table() { # name, glob, value-of
		echo "const $1: Record<string, any> = {"
		for f in $2; do
			[ -e "$f" ] || continue
			n="../../../../ui/cuts/${f#"$cuts"/}"
			case "$3" in
			url) echo "  \"$n\": \"/cuts/thumbs/$(basename "$f")\"," ;;
			*) echo "  \"$n\": () => import(\"$n\")," ;;
			esac
		done
		echo '};'
	}
	table own "$cuts/*.ts" load
	table files "$cuts/*.js" load
	table kits "$cuts/kit/kit.js" load
	table thumbs "$cuts/thumbs/*.jpg" url
	grep -v 'import\.meta\.glob' "$v1z/web/ui/src/cuts/catalog.ts" | sed '/^import /d'
} >"$ui/src/cuts/catalog.ts"
cp -R "$cuts/thumbs" "$hud/dist/cuts/thumbs"
# the face the type cuts are set in
mkdir -p "$hud/dist/cuts/font" && cp "$repo"/ui/cuts/font/* "$hud/dist/cuts/font/"

esbuild "$hud/src/main.ts" "$repo/android/hud/display.ts" --bundle --format=esm --splitting --target=es2022 --minify \
	--alias:@v1z/ui="$ui/src" \
	--alias:@msgpack/msgpack="$pkg/package/dist.esm/index.mjs" \
	--loader:.woff2=file --loader:.svg=file --loader:.png=file --loader:.ttf=file \
	--asset-names=[name]-[hash] --chunk-names=[name]-[hash] --entry-names=[name] \
	--outdir="$hud/dist/assets" --log-level=warning
[ -d "$hud/public" ] && cp -R "$hud/public/." "$hud/dist/"
cat >"$hud/dist/index.html" <<'HTML'
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <meta name="theme-color" content="#0b0d14" />
    <title>V1Z</title>
    <link rel="stylesheet" href="/assets/main.css" />
  </head>
  <body>
    <div id="root"></div>
    <script>
      // what a type cut is handed: the face, and the tracker's CUT TEXT
      (() => {
        new FontFace("Stencil Gothic", "url(/cuts/font/StencilGothic.ttf)").load().then((f) => document.fonts.add(f)).catch(() => {});
        const pull = () => fetch("/api/cut-text").then((r) => r.json()).then((j) => { globalThis.CUT_TEXT = j.text; }).catch(() => {});
        pull();
        setInterval(pull, 1000);
      })();
    </script>
    <script type="module" src="/assets/main.js"></script>
  </body>
</html>
HTML
# The droid's own display page: only the cuts (no HUD), with transitions. It
# imports V1Z's cut runtime and the transition layer beside it, so a cut change
# crossfades/wipes/iris's while both cuts keep drawing.
cat >"$hud/dist/display.html" <<'HTML'
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <meta name="theme-color" content="#0b0d14" />
    <title>V1Z</title>
    <style>
      html, body { margin: 0; height: 100%; background: transparent; overflow: hidden; }
      #root { position: relative; width: 100vw; height: 100vh; }
      #root canvas { position: absolute; inset: 0; }
    </style>
  </head>
  <body>
    <div id="root"></div>
    <script>
      // what a type cut is handed: the face, and the tracker's CUT TEXT
      (() => {
        new FontFace("Stencil Gothic", "url(/cuts/font/StencilGothic.ttf)").load().then((f) => document.fonts.add(f)).catch(() => {});
        const pull = () => fetch("/api/cut-text").then((r) => r.json()).then((j) => { globalThis.CUT_TEXT = j.text; }).catch(() => {});
        pull();
        setInterval(pull, 1000);
      })();
    </script>
    <script type="module" src="/assets/display.js"></script>
  </body>
</html>
HTML
echo "$hud/dist"
