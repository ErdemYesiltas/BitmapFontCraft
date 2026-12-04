# BitmapFontCraft

BitmapFontCraft turns a font into a bitmap font. Add a font, style its glyphs in layers, pick the characters you need, and export a BMFont description (XML or text) with its PNG pages, ready for any game engine that reads BMFont.

```text
┌ Open · Save · Undo · Redo · Export ZIP          preview text · samples · language ┐
│ Fonts            │ your text, set with the font                │ Character          │
│ Character Styles │ the atlas page(s), file name and size       │ Layers             │
│                  │                                             │ Effects            │
│                  │                                             │ Character Set      │
│                  │                                             │ Export             │
└ glyphs · pages · kerning pairs · fill · missing · generation time     − 100% + Fit ┘
```

Every change regenerates the atlas and the preview at once. The preview fits the window, or zooms from 10% to 1600% with the status bar, the shortcuts below, or Cmd+scroll and pinch; enlarged texels stay crisp squares.

## Features

- **Fonts**: TTF, OTF, TTC/OTC, WOFF and WOFF2, added with Open or by dropping them on the window. A collection adds every face it holds.
- **Layered style**: up to 24 layers, drawn bottom first. Each layer has:
  - a fill: none, a colour with alpha, or a gradient (up to 16 stops)
  - a stroke: outside, center or inside
  - an offset and a shadow
  - opacity, one of 12 blend modes and a tint
- **Character**: size, horizontal and vertical scale, tracking, leading, and whether a gradient spans the whole line or each glyph.
- **Character styles**: up to 32 groups of characters with their own settings:
  - their own typeface, for example to fill in characters the main typeface lacks
  - their own layers
  - a size scale, an X shift, a baseline shift and an advance
- **Effects**: Bevel & Emboss, Outer Glow and Drop Shadow.
- **Character set**:
  - presets: ASCII, Latin-1, Latin Extended-A, Turkish, Cyrillic, Greek
  - Unicode ranges (`U+0020-007E, U+20AC`) and any extra characters
  - digits, separators and the figures of the locales you ship
  - A–Z for ISO currency codes, and currency symbols (none, all or a list), with a report of which currencies the font can draw
  - a list of the characters the font does not have
- **Bake**: scale, supersampling, padding, extrude, kerning (from GPOS or `kern`), maximum page size, power-of-two pages and multiple pages.
- **Export**: a ZIP with the BMFont XML or text file and its PNG pages.
- **Documents**: `.bfcraft` files keep the settings together with the font files they use, so a document opens the same on any machine.
- **Undo and redo**: every edit is a step; quick edits to the same part merge into one.
- **Languages**: English and Turkish, following the system or picked in the toolbar.

| Shortcut | Does |
| --- | --- |
| Cmd+O | Open fonts or a `.bfcraft` document |
| Cmd+S / Cmd+Shift+S | Save / Save As |
| Cmd+E | Export ZIP |
| Cmd+Z / Cmd+Shift+Z | Undo / Redo |
| Cmd+= / Cmd+- | Zoom the preview in / out |
| Cmd+0 / Cmd+1 | Fit the preview / show it at actual pixels |

## Build and run

Rust 1.95 or newer:

```sh
cargo run --release -p bitmapfontcraft -- [font or .bfcraft files]
cargo test --workspace
```

| Crate | What it is |
| --- | --- |
| `crates/app` (`bitmapfontcraft`) | The desktop app |
| `crates/core` (`bitmapfontcraft-core`) | Everything that makes the font: no UI, deterministic, builds for `wasm32-unknown-unknown` |

The core on its own bakes a font from the command line:

```sh
cargo run --release --example bake -- font.ttf out/ [settings.json]
```

## License

MIT or Apache-2.0. The test fonts in `crates/core/tests/fonts` are under the SIL Open Font License (`*-OFL.txt` beside them).
