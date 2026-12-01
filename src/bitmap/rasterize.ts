import type { Font, Glyph } from 'fontkit';
import { effectMargins } from './effects';
import type { BitmapSettings } from './settings';

export interface GlyphImage {
  codePoint: number;
  canvas: HTMLCanvasElement | null;
  width: number;
  height: number;
  xoffset: number;
  yoffset: number;
  xadvance: number;
}

export function lineMetrics(font: Font, settings: BitmapSettings) {
  const scale = settings.size / font.unitsPerEm;
  return {
    scale,
    base: Math.round(font.ascent * scale),
    lineHeight: Math.round((font.ascent - font.descent + font.lineGap) * scale * settings.lineSpacing),
  };
}

/** Sharper miter corners fall back to bevel; it also bounds how far a corner can reach. */
const miterLimit = 2;

/** Pixels each glyph image extends past its outline on every side, for stroke, padding and effects. */
function margins(settings: BitmapSettings) {
  const { width, join } = settings.stroke;
  const stroke = (width / 2) * (join === 'miter' ? miterLimit : 1);
  const extra = stroke + settings.atlas.padding + 1;
  const effects = effectMargins(settings);
  return {
    left: Math.ceil(extra + effects.left),
    right: Math.ceil(extra + effects.right),
    top: Math.ceil(extra + effects.top),
    bottom: Math.ceil(extra + effects.bottom),
  };
}

export function rasterizeGlyph(font: Font, glyph: Glyph, codePoint: number, settings: BitmapSettings): GlyphImage {
  const { scale, base } = lineMetrics(font, settings);
  const xadvance = Math.round(glyph.advanceWidth * scale);
  const bbox = glyph.path.bbox;
  if (!glyph.path.commands.length || !Number.isFinite(bbox.minX) || bbox.width <= 0 || bbox.height <= 0) {
    return { codePoint, canvas: null, width: 0, height: 0, xoffset: 0, yoffset: 0, xadvance };
  }
  const margin = margins(settings);
  const left = Math.floor(bbox.minX * scale) - margin.left;
  const right = Math.ceil(bbox.maxX * scale) + margin.right;
  const top = Math.ceil(bbox.maxY * scale) + margin.top;
  const bottom = Math.floor(bbox.minY * scale) - margin.bottom;
  const width = right - left;
  const height = top - bottom;

  // Outline at supersampled resolution; font units are y-up, canvas is y-down.
  const ss = settings.supersample;
  const layer = document.createElement('canvas');
  layer.width = width * ss;
  layer.height = height * ss;
  const context = layer.getContext('2d')!;
  context.setTransform(ss * scale, 0, 0, -ss * scale, -left * ss, top * ss);
  const path = new Path2D(glyph.path.toSVG());
  if (settings.stroke.width > 0) {
    context.lineWidth = settings.stroke.width / scale;
    context.lineJoin = settings.stroke.join;
    context.miterLimit = miterLimit;
    context.strokeStyle = settings.stroke.color;
    context.stroke(path);
  }
  if (settings.fill.type === 'gradient') {
    // In font units, so every glyph shares one gradient from the ascender to the descender.
    const gradient = context.createLinearGradient(0, font.ascent, 0, font.descent);
    gradient.addColorStop(0, settings.fill.top);
    gradient.addColorStop(1, settings.fill.bottom);
    context.fillStyle = gradient;
  } else {
    context.fillStyle = settings.fill.color;
  }
  context.fill(path);

  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const output = canvas.getContext('2d')!;
  output.imageSmoothingQuality = 'high';
  output.drawImage(layer, 0, 0, width, height);
  return { codePoint, canvas, width, height, xoffset: left, yoffset: base - top, xadvance };
}
