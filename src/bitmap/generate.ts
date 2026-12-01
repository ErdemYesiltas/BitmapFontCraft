import type { Font } from 'fontkit';
import { MaxRectsPacker } from 'maxrects-packer';
import { currencyReport, resolveCharset, type CurrencyReport } from './charset';
import { applyEffects, effectMargins } from './effects';
import { kerningLimit, kerningPairs } from './kerning';
import type { BitmapChar, BitmapFontData } from './model';
import { lineMetrics, rasterizeGlyph, type GlyphImage } from './rasterize';
import { hasEffects, scaleEffects, scaleRecipe, type BitmapSettings, type Override, type Recipe } from './settings';

/** Finds a typeface by its font key; undefined when it is not loaded (the main typeface is used then). */
export type FontResolver = (key: string) => Font | undefined;

export class GenerateError extends Error {
  constructor(readonly code: 'empty' | 'glyphTooLarge' | 'atlasFull') {
    super(code);
  }
}

export interface Generated {
  data: BitmapFontData;
  pages: HTMLCanvasElement[];
  missing: number[];
  kerningSkipped: boolean;
  currencies: CurrencyReport | null;
  /** Share of the atlas area covered by glyph images, 0–1. */
  fill: number;
  ms: number;
}

export function pageFile(name: string, page: number, pages: number) {
  return pages === 1 ? `${name}.png` : `${name}_${page}.png`;
}

/** Repeats each glyph image's edge pixels `size` px outward, so filtering never samples a neighbour. */
function extrude(page: HTMLCanvasElement, chars: BitmapChar[], size: number) {
  if (!size) return;
  const context = page.getContext('2d')!;
  context.imageSmoothingEnabled = false;
  for (const { x, y, width, height } of chars) {
    if (!width || !height) continue;
    context.drawImage(page, x, y, width, 1, x, y - size, width, size);
    context.drawImage(page, x, y + height - 1, width, 1, x, y + height, width, size);
    context.drawImage(page, x, y - size, 1, height + 2 * size, x - size, y - size, size, height + 2 * size);
    context.drawImage(page, x + width - 1, y - size, 1, height + 2 * size, x + width, y - size, size, height + 2 * size);
  }
}

export async function generate(font: Font, settings: BitmapSettings, resolve: FontResolver): Promise<Generated> {
  const started = performance.now();
  const { bake } = settings;
  const recipe = scaleRecipe(settings.recipe, bake.scale);
  const effects = scaleEffects(settings.effects, bake.scale);
  const withEffects = hasEffects(effects);
  const reserve = effectMargins(effects);
  const margin = {
    left: Math.ceil(reserve.left), right: Math.ceil(reserve.right),
    top: Math.ceil(reserve.top), bottom: Math.ceil(reserve.bottom),
  };

  // A character style's characters join the charset; the last style naming a character wins.
  const styleOf = new Map<number, Override>();
  for (const style of settings.overrides) {
    for (const char of style.chars) {
      const codePoint = char.codePointAt(0)!;
      if (codePoint >= 0x20) styleOf.set(codePoint, style);
    }
  }
  const charset = resolveCharset(settings.charset);
  const { currencies } = charset;
  const requested = [...new Set([...charset.codePoints, ...styleOf.keys()])].sort((a, b) => a - b);
  const fontOf = (codePoint: number) => {
    const key = styleOf.get(codePoint)?.font;
    return (key && resolve(key)) || font;
  };
  // A space is always drawable, even when the font maps it to .notdef.
  const drawable = (codePoint: number) => codePoint === 0x20 || fontOf(codePoint).hasGlyphForCodePoint(codePoint);
  const codePoints = requested.filter(drawable);
  const missing = requested.filter(codePoint => !drawable(codePoint));
  if (!codePoints.some(codePoint => codePoint !== 0x20)) throw new GenerateError('empty');

  const { base } = lineMetrics(font, recipe);
  const styled = new Map<Override, Recipe>();
  const recipeOf = (style: Override) => {
    let own = styled.get(style);
    if (!own) {
      const layers = style.layers ? scaleRecipe({ ...settings.recipe, layers: style.layers }, bake.scale).layers : recipe.layers;
      own = { ...recipe, font: { ...recipe.font, size: recipe.font.size * style.scale }, layers };
      styled.set(style, own);
    }
    return own;
  };
  const glyphs = codePoints.map(codePoint => {
    const style = styleOf.get(codePoint);
    const face = fontOf(codePoint);
    const glyph = rasterizeGlyph(face, face.glyphForCodePoint(codePoint), codePoint, style ? recipeOf(style) : recipe,
      bake.supersample, margin, base);
    if (style) {
      glyph.xoffset += Math.round(style.offset.x * bake.scale);
      glyph.yoffset += Math.round(style.offset.y * bake.scale);
      glyph.xadvance += Math.round(style.advance * bake.scale);
    }
    return glyph;
  });

  const e = bake.extrude;
  const packer = new MaxRectsPacker<{ x: number; y: number; width: number; height: number; data: GlyphImage; oversized?: boolean }>(
    bake.maxSize, bake.maxSize, bake.padding, { smart: true, pot: bake.pot, square: false, allowRotation: false, border: bake.padding });
  for (const glyph of glyphs) if (glyph.canvas) packer.add(glyph.width + 2 * e, glyph.height + 2 * e, glyph);
  const bins = packer.bins;
  if (bins.some(bin => bin.rects.some(rect => rect.oversized))) throw new GenerateError('glyphTooLarge');
  if (bins.length > 1 && !bake.multiPage) throw new GenerateError('atlasFull');

  const placement = new Map<GlyphImage, { x: number; y: number; page: number }>();
  const pageCount = Math.max(bins.length, 1);
  // Pages share one size, the largest bin, so the font header can state a single scaleW/scaleH.
  const scaleW = Math.max(1, ...bins.map(bin => bin.width));
  const scaleH = Math.max(1, ...bins.map(bin => bin.height));
  const drawn = Array.from({ length: pageCount }, (_, index) => {
    const canvas = document.createElement('canvas');
    canvas.width = scaleW;
    canvas.height = scaleH;
    const context = canvas.getContext('2d')!;
    for (const rect of bins[index]?.rects ?? []) {
      context.drawImage(rect.data.canvas!, rect.x + e, rect.y + e);
      placement.set(rect.data, { x: rect.x + e, y: rect.y + e, page: index });
    }
    return canvas;
  });

  const chars: BitmapChar[] = glyphs.map(glyph => {
    const place = placement.get(glyph) ?? { x: 0, y: 0, page: 0 };
    return {
      id: glyph.codePoint, x: place.x, y: place.y, width: glyph.width, height: glyph.height,
      xoffset: glyph.xoffset, yoffset: glyph.yoffset, xadvance: glyph.xadvance, page: place.page,
    };
  });

  const pages = withEffects ? await Promise.all(drawn.map(page => applyEffects(page, effects))) : drawn;
  for (const [index, page] of pages.entries()) extrude(page, chars.filter(char => char.page === index), e);

  const { scale, lineHeight } = lineMetrics(font, recipe);
  // Kerning comes from the main typeface, so only pairs it draws itself.
  const kernable = codePoints.filter(codePoint => fontOf(codePoint) === font);
  const kerningSkipped = bake.kerning && kernable.length > kerningLimit;
  const kernings = bake.kerning && !kerningSkipped
    ? kerningPairs(font, kernable)
        .map(([first, second, units]) => ({ first, second, amount: units * scale * recipe.font.scaleX }))
        .filter(pair => Math.abs(pair.amount) >= 0.5)
        .map(pair => ({ ...pair, amount: Math.round(pair.amount) }))
    : [];

  const used = glyphs.reduce((sum, glyph) => sum + glyph.width * glyph.height, 0);
  return {
    data: {
      info: {
        face: font.familyName || font.postscriptName || settings.name,
        size: Math.round(recipe.font.size),
        bold: false,
        italic: false,
        padding: [0, 0, 0, 0],
        spacing: [bake.padding, bake.padding],
      },
      common: { lineHeight, base, scaleW, scaleH },
      pages: pages.map((_, id) => ({ id, file: pageFile(settings.name, id, pageCount) })),
      chars,
      kernings,
    },
    pages,
    missing,
    kerningSkipped,
    currencies: currencies.size ? currencyReport(currencies, drawable) : null,
    fill: used / (scaleW * scaleH * pageCount),
    ms: Math.round(performance.now() - started),
  };
}
