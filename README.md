# BitmapFontCraft

BitmapFontCraft turns a font into a bitmap font. Pick an installed font or add a font file, style it, and export a BMFont package. Inside the app, PixiJS renders the effects and the preview; the exported files are plain BMFont and tied to no engine. It runs as a Craft editor inside StudioCraft, the same way Spine Studio does, and it can also run as a standalone macOS app. The design is in [DESIGN.md](DESIGN.md).

- **Interface**: a desktop creative-app layout:
  - menus, an options bar and tools (Move, Hand, Zoom)
  - a document tab and a status bar
  - collapsible docked panels: Fonts, Character, Layers, Properties, Effects, Character Set, Export, History
  - dark, light and system themes; English and Turkish
- **Fonts**: TTF, OTF, WOFF, WOFF2 and TTC files added with Open or by drag and drop. Installed fonts come from StudioCraft's font bridge, or from the Local Font Access API in Chromium. Every font is listed in its own face.
- **Layered style**: up to 24 layers, drawn bottom first. Each layer has:
  - a fill: none, a colour with alpha, or a gradient
  - a stroke: outside, center or inside
  - an offset and a shadow
  - opacity, a blend mode and a tint
- **Character**: size, horizontal and vertical scale, tracking, leading, and whether a gradient spans the line or the glyph.
- **Character styles**: picked characters can have their own typeface (also to fill in characters the main typeface lacks), their own layers, a size scale, an X shift, a baseline shift and an advance. While a style is picked, the Fonts and Layers panels edit it; clicking an atlas glyph with the Hand tool adds it to the style or takes it out.
- **Effects** (Pixi filters on the whole glyph): Bevel & Emboss, Outer Glow, Drop Shadow.
- **Character set**:
  - presets and Unicode ranges
  - digits, separators and each locale's figure characters (via `Intl`)
  - A–Z for ISO codes
  - currency symbols (none, all or a list), with a report of which currencies can be drawn
- **Bake**: scale, supersampling, padding, extrude, kerning, page size, power-of-two pages, multiple pages.
- **Export**: a ZIP with BMFont XML (or text) and its PNG pages. The live preview is a Pixi stage: Pixi's own BMFont parser reads the file that would be exported, and `BitmapText` draws from it.
- **Undo and redo**: labelled steps; edits of the same kind merge into one step.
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
