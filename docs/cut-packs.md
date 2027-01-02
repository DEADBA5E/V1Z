# Cut packs

A pack is a zip of cuts and scenes that stays zipped. V1Z loads packs beside what it ships, so a
person's own visuals live with them and not in this repo. It is for friends handing each other packs,
not for strangers: no store, no signing, no accounts between them.

## The cartridge
`sayless.zip`, read in place and never unpacked:

    manifest.json
    cuts/10-sand-plate.js      cuts/10-sand-plate.jpg
    scenes/chladni-drum.wgsl   scenes/chladni-drum.jpg

    {
      "type": "cut-pack",
      "id": "sayless",
      "name": "SAYLESS",
      "author": "csquared",
      "version": 3,
      "pieces": [
        {"kind": "cut", "name": "10-sand-plate", "file": "cuts/10-sand-plate.js", "thumb": "cuts/10-sand-plate.jpg"},
        {"kind": "scene", "name": "native/chladni-drum", "file": "scenes/chladni-drum.wgsl", "thumb": "scenes/chladni-drum.jpg"}
      ]
    }

- Only what the manifest lists is loaded. A `type` other than `cut-pack`, a listed file that is missing, or a
  piece over today's caps (256 KB source, 512 KB picture) refuses the whole pack, saying which.
- Piece names do not change, so hides, tags, looks and cues keep working.
- When a pack and the app both have a name, the pack's is played. Between two packs, the first added.
- `id` is the pack; `version` is for people to read. Whether a pack changed is its ETag's to say.

A pack holds everything it needs: sources and pictures, never links, so it plays with no internet.
SAYLESS, 96 pieces, is 1.4 MB.

## Making one
MAKE A PACK on the PACKS tab: pick cuts, scenes and palettes, name it, and it is on the shelf, to
download as a zip or save to deadstream. Made again under its name, it is its next version. MilkDrop
presets, and the scenes compiled into V1Z, have no source to pack; every V1Z has them already.

## A PNG is a cut
PNG TO CUT (`/dig/png`) shows a PNG twice, with the size of each: the original inside a cut, and
compiled, its flat colors traced to outlines, at most 8 of them. The one picked goes in the pack
"my cuts", where any other pack can pick it. Logos and flat art compile well; gradients band.
Either can take the show's colors: its darks and lights are laid along the palette, as strongly as
the color fader says. The same page saves four colors as a palette, the picture's own to start with. That is how a pack
carries a brand, with no fonts in it. On a device every cut is drawn at 960x540, compiled or not.

## Palettes
A piece of kind `palette`: a file of four colors, darkest first, `["#3a0a4f", ...]`. It joins the
color choices while its pack is here.

## The cartridge
A pack is one type of cartridge: a zip that stays zipped, with one `manifest.json` at its root whose
`type` says what is inside and so which app plays it. The type is the whole contract: V1Z plays
`cut-pack` and refuses any other by name.

## Packs in DIG
SCENES and CUTS list the packs by name in the left bar, above the folders, and show each pack's pieces
under its name. Drag a piece onto a pack made here to add it, or onto `+ pack` to start one with it. A
pack that came from a link is its maker's to change. On a touch screen a drag scrolls; there, CHANGE on
the PACKS tab picks pieces. A MilkDrop preset has no source here, so it goes in no pack made here.

## Where a pack comes from
| source | what V1Z does |
|---|---|
| deadstream | signed in: lists the account's packs, and adds them |
| a URL | fetches the zip. No account |
| a friend's V1Z | the same as a URL: every V1Z serves the packs it holds at `/packs/<id>.zip`, with an ETag, to the network it is on |
| the app | what this repo ships, as today (later: packs on deadba5e.com) |

Refresh is a `HEAD`: V1Z keeps each pack's ETag, and downloads the zip only when the server's
differs. A server that sends no ETag is downloaded whole and compared by sha256.

V1Z keeps its copy of each zip in its files folder, so a show never needs the network. A refresh that
fails keeps the copy it has.

## MilkDrop presets in a pack

A piece of kind `preset` is a `.milk` file, named by its path in the library without the extension
(`Dancer/Aurora/Jc - Flower`), so the survey's tags (`assets/presets.json`) still find it: what it
calls strobe, broken or slow is never dealt, a pack added mid-show included. MilkDrop reads files,
so the preset going on air is written beside `quiet.milk`; the rest stay in the zip. The pack tool
takes a whole library: `"presets": {"dir": "...", "take": ["*"]}`.

## Know before adding one
A cut is JavaScript: adding a pack runs its author's code inside V1Z. That is fine from a friend. V1Z
never adds or refreshes a pack by itself.
