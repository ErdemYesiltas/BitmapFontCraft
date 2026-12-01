# BitmapFontCraft

BitmapFontCraft turns a font into a bitmap font. Pick an installed font or add a font file, style it, and export a BMFont package. Inside the app, PixiJS renders the effects and the preview; the exported files are plain BMFont and tied to no engine. It runs as a Craft editor inside StudioCraft, the same way Spine Studio does, and it can also run as a standalone macOS app. The design is in [DESIGN.md](DESIGN.md).

- **Fonts**: TTF, OTF, WOFF, WOFF2 and TTC files, added with Open or by drag and drop. Installed fonts come from StudioCraft's font bridge, or from the Local Font Access API in Chromium.
- **Style**:
  - character set presets, Unicode ranges and extra characters
  - size, line spacing and supersampling
  - solid or gradient fill, and stroke
  - Pixi filter effects: bevel, glow and drop shadow
  - kerning taken from the font
  - MaxRects atlas settings
- **Export**: a ZIP with a BMFont text `.fnt` and its PNG pages. The live preview is a Pixi stage: Pixi's own BMFont parser reads that `.fnt`, and `BitmapText` draws from it. Scroll to zoom, drag to pan, and hover the atlas to inspect a glyph.
- **`.bfcraft` documents**: these embed the source font file together with its settings.

## Develop

```sh
npm install
npm run dev        # http://127.0.0.1:5177/, rebuilds on change
npm run typecheck
npm run build      # dist/ with index.html, bitmapfontcraft.js, bitmapfontcraft.css, licenses/
```

`node build.mjs <dir>` builds into another folder. StudioCraft's packaging script uses this to write `CraftApps/bitmapfontcraft-web-<version>/`.

## StudioCraft

- StudioCraft delivers a project file as a synthetic `drop` event. It waits until the page has a native `drop` listener on `window`, which `App.tsx` registers.
- Saving goes through a download, which StudioCraft turns into a save panel in the project folder.
- Installed fonts need the launcher to serve `__system-fonts/index.json` and `__system-fonts/<id>`; see DESIGN.md §2.3.
- `./package-macos.sh` builds `dist/BitmapFontCraft.app` from the sibling `studiocraft-launcher` checkout. Set `STUDIOCRAFT_PATH` if that checkout lives somewhere else.
- The launcher still needs the registration listed in DESIGN.md §2.2.
