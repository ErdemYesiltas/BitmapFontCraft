# FontCraft

FontCraft is a general-purpose webfont viewer and bitmap font generator. It does not depend on any game engine or rendering library. It runs as a Craft editor inside StudioCraft, the same way Spine Studio does, and it can also run as a standalone macOS app. The design is in [DESIGN.md](DESIGN.md).

- **Preview**: a size waterfall, a metric lines overlay, font info and the license's embedding permission.
- **Glyphs**: every character in the font, searchable by character, `U+` code or glyph name.
- **Bitmap Font**: character set presets and Unicode ranges, fill, stroke, shadow, kerning taken from the font, and a MaxRects atlas. It exports a ZIP with a BMFont text `.fnt` and its PNG pages. The preview re-reads the `.fnt` it would export and draws from that.
- `.fontcraft` documents embed the font bytes along with the settings, so a document reopens the same way on any machine.

## Develop

```sh
npm install
npm run dev        # http://127.0.0.1:5177/, rebuilds on change
npm run typecheck
npm run build      # dist/ with index.html, fontcraft.js, fontcraft.css, licenses/
```

`node build.mjs <dir>` builds into another folder. StudioCraft's packaging script uses this to write `CraftApps/fontcraft-web-<version>/`. The license file of every bundled package is copied to `licenses/`.

## StudioCraft

- StudioCraft delivers a project file as a synthetic `drop` event and waits until the page has a native `drop` listener on `window`. `App.tsx` registers that listener.
- Saving goes through a download. StudioCraft turns it into a save panel that opens in the project folder.
- `./package-macos.sh` builds `dist/FontCraft.app` from the sibling `studiocraft-launcher` checkout. Set `STUDIOCRAFT_PATH` if that checkout is somewhere else.
- The launcher still needs the changes listed in DESIGN.md §2.2: the `craft-apps.json` entry, the port and the generalised executable-name check. Until they land, neither the tab nor the standalone app can find these files.
