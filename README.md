# BitmapFontCraft

BitmapFontCraft turns a font into a bitmap font: pick a font, style it in layers, and export BMFont (XML or text) with PNG pages. This is the Rust rewrite of FontsCraft 0.2 (`~/Developer/FontsCraft`, TypeScript + PixiJS) on [craft-libs](https://github.com/storytold/craft-libs).

| Crate | What it is |
| --- | --- |
| `crates/core` (`bitmapfontcraft-core`) | The model, no UI and no craft dependency, builds for `wasm32-unknown-unknown` |
| `crates/app` (`bitmapfontcraft`) | The editor on craft-ui |

## Core

```text
font bytes ─▶ Font ─▶ rasterize (layers, supersampled) ─▶ effects ─▶ pack ─▶ pages + extrude ─▶ BMFont
```

| Module | Does |
| --- | --- |
| `settings` | The `.bfcraft` settings field for field (serde mirror of FontsCraft's zod schema), limits, bake scaling |
| `font` | TTF, OTF, TTC/OTC, WOFF, WOFF2 (`skrifa`, `wuff`): metrics, cmap, advances, outlines, `fsType` |
| `charset` | Presets, Unicode ranges, digits, separators, A–Z, each locale's figures and currency symbols, currency report |
| `raster` | One glyph through every layer: fill, stroke (outside / center / inside), gradient, offset, shadow, tint, opacity, 12 blend modes (`tiny-skia`) |
| `effects` | Bevel, Glow and Drop Shadow on the CPU, after pixi-filters 6 |
| `pack` | MaxRects packing with padding, power-of-two pages and multiple pages |
| `kerning` | Pair kerning from shaping (`harfrust`: GPOS or `kern`) |
| `generate` | All of the above into a `Generated` (BMFont data, straight RGBA pages, missing characters, fill) |
| `bmfont`, `export` | BMFont XML and text writers, a reader for both, export file list with PNGs |
| `document` | `.bfcraft` format 2 read and write, fonts embedded with SHA-256 |
| `preview` | A sample text set with the generated font, the way an engine draws it |

Every function is deterministic: no clock, no randomness, no file system.

## App

```text
┌ options bar: Open · Save · Undo · Redo · Export ZIP          preview text · samples ┐
│ Fonts            │ preview text                              │ Character          │
│ Character Styles │ atlas page(s) with file name and size     │ Layers (+ editor)  │
│                  │                                           │ Effects            │
│                  │                                           │ Character Set      │
│                  │                                           │ Export             │
└ status: glyphs · pages · kerning pairs · fill · missing · time · messages · language ┘
```

| Part | How |
| --- | --- |
| Document | `doc.rs`: the added typefaces (kept for good, keyed `added:N`) and an undo history of `Snapshot { settings, main }` |
| Editing | Each column edits a copy of the snapshot; a changed copy goes back through `validate()` as one step. Edits to one part within 600 ms merge; adding, deleting or moving a layer or style, and picking a typeface, are steps of their own |
| Generating | Synchronously when the document's revision changes (release: ~30 ms for ASCII at 64 px) |
| Files | Open fonts or a `.bfcraft` (Cmd+O, or drop them on the window), Save / Save As, Export ZIP (Cmd+E) with the description and PNG pages |
| Words | `words.rs` (English) and `locales/tr/bitmapfontcraft.tsv`; most Turkish comes from FontsCraft's `tr.json`. The interface language and recent files are in the app's settings |
| Tests | `doc.rs`, `history.rs`, `prefs.rs`, `words.rs` unit tests; `screen.rs` drives the shell headless (`craft::ui::testing::Fixture`) |

Not in the app yet: installed system fonts (only added files), a colour picker (colours are a swatch and hex digits), dragging layers and gradient stops (buttons instead), clicking glyphs in the atlas to add them to a style, zoom and the backdrop choice.

```sh
CRAFT_I18N_DIR=<craft-i18n checkout> cargo run -p bitmapfontcraft -- [font or .bfcraft files]
```

## Checked against FontsCraft

`oracle/run.mjs` runs FontsCraft's own code and libraries (from its `node_modules`, read only) and writes what the tests compare with:

- fontkit's metrics, advances, outline bounds and kerning for two OFL test fonts (Abel: legacy `kern`, ABeeZee: GPOS); all 1,131 kerning pairs match, and every glyph lands where fontkit's outline box puts it, also stretched by scaleX/scaleY;
- FontsCraft's `defaultSettings` and a sample with every optional field, both accepted by its zod schema, read and written back the same;
- `resolveCharset` for three charsets, including every currency in every studio locale;
- `crates/core/data/intl.tsv`, the `Intl` table the charset reads.

WOFF is tested with a stored WOFF 1.0 the test builds; CFF (`.otf`), `.ttc` and WOFF2 were baked by hand with the `bake` example (STIX, Helvetica, Avenir Next, a craft-libs WOFF2 fixture).

`node oracle/run.mjs check <file.bfcraft>` runs a document through FontsCraft's schema; the `documents_round_trip` test leaves one in `target/tmp/sample.bfcraft`.

```sh
node oracle/run.mjs                       # regenerate (FONTSCRAFT_DIR defaults to ../FontsCraft)
cargo test
cargo run --release --example bake -- font.ttf out/ [settings.json]
```

## Where it differs from FontsCraft

| Area | FontsCraft | Here |
| --- | --- | --- |
| Locale figures and currency symbols | The browser's `Intl` at run time | `data/intl.tsv` from Node 22 (ICU 78): 72 locales, 162 currencies. A locale outside it falls back to its language, else it is skipped |
| Effects | Pixi filters on the GPU, once per page | The same filters' maths on the CPU, per glyph (each glyph reserves the effect's reach, so the result is the same) |
| Packing | `maxrects-packer` smart mode | Own MaxRects (best short side fit), smallest page that fits; positions differ, rules (padding, border, POT, shared page size) are the same |
| Kerning | fontkit `layout` | harfrust shaping; HarfBuzz splits a legacy `kern` value over both glyphs, so the pair amount is where the second glyph lands |
| Export | One ZIP | A list of `(file name, bytes)`; the app writes or zips it |

Kept as FontsCraft has it: the text writer's `redChnl/greenChnl/blueChnl` are 0 while the XML writer's are 4.

## Toolchain

The launcher's toolchain (rustc 1.100.1):

```sh
export T=~/Developer/studiocraft-launcher/app/target/toolchain
export RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo PATH="$T/cargo/bin:$PATH"
```

Test fonts in `crates/core/tests/fonts` are under the SIL Open Font License (`*-OFL.txt` beside them).
