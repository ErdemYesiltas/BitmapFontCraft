import type { Font } from 'fontkit';
import { MaxRectsPacker } from 'maxrects-packer';
import { resolveCharset } from './charset';
import { kerningLimit, kerningPairs } from './kerning';
import type { BitmapChar, BitmapFontData } from './model';
import { lineMetrics, rasterizeGlyph, type GlyphImage } from './rasterize';
import { applyEffects } from './effects';
import { hasEffects, type BitmapSettings } from './settings';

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
  /** Share of the atlas area covered by glyph images, 0–1. */
  fill: number;
}

export function pageFile(name: string, page: number, pages: number) {
  return pages === 1 ? `${name}.png` : `${name}_${page}.png`;
}

export async function generate(font: Font, settings: BitmapSettings): Promise<Generated> {
  const requested = resolveCharset(settings.charset);
  const codePoints = requested.filter(codePoint => font.hasGlyphForCodePoint(codePoint));
  const missing = requested.filter(codePoint => !font.hasGlyphForCodePoint(codePoint));
  if (!codePoints.length) throw new GenerateError('empty');

  const glyphs = codePoints.map(codePoint =>
    rasterizeGlyph(font, font.glyphForCodePoint(codePoint), codePoint, settings));

  const { atlas } = settings;
  const packer = new MaxRectsPacker<{ x: number; y: number; width: number; height: number; data: GlyphImage; oversized?: boolean }>(
    atlas.maxSize, atlas.maxSize, atlas.spacing, { smart: true, pot: atlas.pot, square: false, allowRotation: false, border: 0 });
  for (const glyph of glyphs) if (glyph.canvas) packer.add(glyph.width, glyph.height, glyph);
  const bins = packer.bins;
  if (bins.some(bin => bin.rects.some(rect => rect.oversized))) throw new GenerateError('glyphTooLarge');
  if (bins.length > 1 && !atlas.multiPage) throw new GenerateError('atlasFull');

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
      context.drawImage(rect.data.canvas!, rect.x, rect.y);
      placement.set(rect.data, { x: rect.x, y: rect.y, page: index });
    }
    return canvas;
  });
  const pages = hasEffects(settings) ? await Promise.all(drawn.map(page => applyEffects(page, settings))) : drawn;

  const chars: BitmapChar[] = glyphs.map(glyph => {
    const place = placement.get(glyph) ?? { x: 0, y: 0, page: 0 };
    return {
      id: glyph.codePoint, x: place.x, y: place.y, width: glyph.width, height: glyph.height,
      xoffset: glyph.xoffset, yoffset: glyph.yoffset, xadvance: glyph.xadvance, page: place.page,
    };
  });

  const { scale, base, lineHeight } = lineMetrics(font, settings);
  const kerningSkipped = settings.kerning && codePoints.length > kerningLimit;
  const kernings = settings.kerning && !kerningSkipped
    ? kerningPairs(font, codePoints)
        .map(([first, second, units]) => ({ first, second, amount: Math.round(units * scale) }))
        .filter(pair => pair.amount !== 0)
    : [];

  const used = glyphs.reduce((sum, glyph) => sum + glyph.width * glyph.height, 0);
  const { padding, spacing } = atlas;
  return {
    data: {
      info: {
        face: font.familyName || font.postscriptName || settings.name,
        size: settings.size,
        bold: false,
        italic: false,
        padding: [padding, padding, padding, padding],
        spacing: [spacing, spacing],
      },
      common: { lineHeight, base, scaleW, scaleH },
      pages: pages.map((_, id) => ({ id, file: pageFile(settings.name, id, pageCount) })),
      chars,
      kernings,
    },
    pages,
    missing,
    kerningSkipped,
    fill: used / (scaleW * scaleH * pageCount),
  };
}
