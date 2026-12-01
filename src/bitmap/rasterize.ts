import type { Font, Glyph } from 'fontkit';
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

/** Pixels each glyph image extends past its outline on every side, for stroke, shadow and padding. */
function margins(settings: BitmapSettings) {
  const { width, join } = settings.stroke;
  const stroke = (width / 2) * (join === 'miter' ? miterLimit : 1);
  const { enabled, x, y, blur } = settings.shadow;
  const shadow = (offset: number) => (enabled ? Math.max(0, offset + blur) : 0);
  const extra = stroke + settings.atlas.padding + 1;
  return {
    left: Math.ceil(extra + shadow(-x)),
    right: Math.ceil(extra + shadow(x)),
    top: Math.ceil(extra + shadow(-y)),
    bottom: Math.ceil(extra + shadow(y)),
  };
}

function rgba(color: string, alpha: number) {
  const value = parseInt(color.slice(1), 16);
  return `rgba(${value >> 16}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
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
  context.fillStyle = settings.fill.color;
  context.fill(path);

  // Downsample, casting the shadow from the finished outline so stroke and fill share one shadow.
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const output = canvas.getContext('2d')!;
  output.imageSmoothingQuality = 'high';
  if (settings.shadow.enabled) {
    output.shadowColor = rgba(settings.shadow.color, settings.shadow.alpha);
    output.shadowOffsetX = settings.shadow.x;
    output.shadowOffsetY = settings.shadow.y;
    output.shadowBlur = settings.shadow.blur;
  }
  output.drawImage(layer, 0, 0, width, height);
  return { codePoint, canvas, width, height, xoffset: left, yoffset: base - top, xadvance };
}
