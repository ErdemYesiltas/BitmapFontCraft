import type { Font, Glyph } from 'fontkit';
import type { Margins } from './effects';
import type { BlendMode, Layer, Paint, Recipe } from './settings';

export interface GlyphImage {
  codePoint: number;
  canvas: HTMLCanvasElement | null;
  width: number;
  height: number;
  xoffset: number;
  yoffset: number;
  xadvance: number;
}

/** Line metrics in output pixels for a recipe already multiplied by the bake scale. */
export function lineMetrics(font: Font, recipe: Recipe) {
  const { size, scaleY, lineSpacing } = recipe.font;
  const scale = size / font.unitsPerEm;
  return {
    scale,
    base: Math.round(font.ascent * scale * scaleY),
    lineHeight: Math.round((font.ascent - font.descent + font.lineGap) * scale * scaleY * lineSpacing),
  };
}

/** How far a layer can draw past the outline, in pixels before scaleX/scaleY. */
function reach(layer: Layer) {
  const stroke = !layer.stroke ? 0 : layer.stroke.align === 'outside' ? layer.stroke.width
    : layer.stroke.align === 'center' ? layer.stroke.width / 2 : 0;
  const offset = Math.max(Math.abs(layer.offset.x), Math.abs(layer.offset.y));
  const shadow = layer.shadow ? layer.shadow.distance + 1.5 * layer.shadow.blur : 0;
  return stroke + offset + shadow;
}

const compositeOf: Record<BlendMode, GlobalCompositeOperation> = {
  normal: 'source-over', add: 'lighter', multiply: 'multiply', screen: 'screen', overlay: 'overlay',
  darken: 'darken', lighten: 'lighten', 'color-dodge': 'color-dodge', 'color-burn': 'color-burn',
  'hard-light': 'hard-light', 'soft-light': 'soft-light', difference: 'difference',
};

function rgba(color: string, alpha: number) {
  const value = parseInt(color.slice(1, 7), 16);
  const own = color.length === 9 ? parseInt(color.slice(7, 9), 16) / 255 : 1;
  return `rgba(${value >> 16}, ${(value >> 8) & 255}, ${value & 255}, ${alpha * own})`;
}

const canvasOf = (width: number, height: number) => {
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, width);
  canvas.height = Math.max(1, height);
  return canvas;
};

interface Box { x0: number; y0: number; x1: number; y1: number }

/**
 * A paint as a canvas style in font units (y up). A gradient runs through the centre of its box,
 * `angle` 90 from top to bottom, reaching the box's edges along that direction.
 */
function styleOf(context: CanvasRenderingContext2D, paint: Paint, box: Box): string | CanvasGradient {
  if (typeof paint === 'string') return paint;
  const radians = (paint.angle * Math.PI) / 180;
  const cx = (box.x0 + box.x1) / 2;
  const cy = (box.y0 + box.y1) / 2;
  const hx = (Math.cos(radians) * (box.x1 - box.x0)) / 2;
  const hy = (Math.sin(radians) * (box.y1 - box.y0)) / 2;
  // Screen y grows downwards, font units upwards.
  const gradient = context.createLinearGradient(cx - hx, cy + hy, cx + hx, cy - hy);
  for (const [offset, color] of [...paint.stops].sort((a, b) => a[0] - b[0])) gradient.addColorStop(offset, color);
  return gradient;
}

/** The ink bounds (alpha > 1) of a canvas, or null when it is empty. */
function inkBounds(canvas: HTMLCanvasElement) {
  const { width, height } = canvas;
  const data = canvas.getContext('2d', { willReadFrequently: true })!.getImageData(0, 0, width, height).data;
  let x0 = width, y0 = height, x1 = -1, y1 = -1;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (data[(y * width + x) * 4 + 3] > 1) {
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        if (y > y1) y1 = y;
      }
    }
  }
  return x1 < 0 ? null : { x: x0, y: y0, width: x1 - x0 + 1, height: y1 - y0 + 1 };
}

/**
 * Draws one glyph with every visible layer of the recipe, bottom first, at `supersample`× and then
 * downsampled, cropped to its ink and surrounded by `margin` transparent pixels (room for effects).
 * `base` is the main typeface's baseline, so glyphs from another typeface sit on the same line.
 */
export function rasterizeGlyph(font: Font, glyph: Glyph, codePoint: number, recipe: Recipe,
    supersample: number, margin: Margins, base: number): GlyphImage {
  const { scale } = lineMetrics(font, recipe);
  const { scaleX: sx, scaleY: sy, letterSpacing } = recipe.font;
  const xadvance = Math.round(glyph.advanceWidth * scale * sx + letterSpacing);
  const empty = { codePoint, canvas: null, width: 0, height: 0, xoffset: 0, yoffset: 0, xadvance };
  const path = glyph.path;
  const bbox = path.bbox;
  const layers = recipe.layers.filter(layer => layer.visible);
  if (!layers.length || !path.commands.length || !Number.isFinite(bbox.minX) || bbox.width <= 0 || bbox.height <= 0) return empty;

  const pad = Math.ceil(Math.max(...layers.map(reach)) * Math.max(sx, sy) + 2);
  const left = Math.floor(bbox.minX * scale * sx) - pad;
  const right = Math.ceil(bbox.maxX * scale * sx) + pad;
  const top = Math.ceil(bbox.maxY * scale * sy) + pad;
  const bottom = Math.floor(bbox.minY * scale * sy) - pad;
  const width = right - left;
  const height = top - bottom;
  const ss = supersample;

  const lineBox = { x0: 0, x1: font.unitsPerEm, y0: font.descent, y1: font.ascent };
  const glyphBox = { x0: bbox.minX, x1: bbox.maxX, y0: bbox.minY, y1: bbox.maxY };
  const box = recipe.gradientBox === 'glyph' ? glyphBox : lineBox;
  const outline = new Path2D(path.toSVG());

  const stack = canvasOf(width * ss, height * ss);
  const output = stack.getContext('2d')!;
  for (const layer of layers) {
    const sheet = canvasOf(width * ss, height * ss);
    const context = sheet.getContext('2d')!;
    // Font units (y up) to supersampled pixels, moved by the layer's offset (y down).
    context.setTransform(ss * scale * sx, 0, 0, -ss * scale * sy, (-left + layer.offset.x * sx) * ss, (top + layer.offset.y * sy) * ss);
    context.lineJoin = 'round';
    context.lineCap = 'round';
    const { stroke, fill } = layer;
    if (stroke && stroke.width > 0 && stroke.align !== 'inside') {
      context.lineWidth = ((stroke.align === 'outside' ? 2 : 1) * stroke.width) / scale;
      context.strokeStyle = styleOf(context, stroke.paint, box);
      context.stroke(outline);
    }
    if (fill) {
      context.fillStyle = styleOf(context, fill, box);
      context.fill(outline);
    }
    if (stroke && stroke.width > 0 && stroke.align === 'inside') {
      context.save();
      context.clip(outline);
      context.lineWidth = (2 * stroke.width) / scale;
      context.strokeStyle = styleOf(context, stroke.paint, box);
      context.stroke(outline);
      context.restore();
    }
    if (layer.tint) {
      // Multiply each pixel's colour by the tint and keep its alpha, so soft edges take the tint too.
      const tint = parseInt(layer.tint.slice(1, 7), 16);
      const r = (tint >> 16) / 255, g = ((tint >> 8) & 255) / 255, b = (tint & 255) / 255;
      const image = context.getImageData(0, 0, sheet.width, sheet.height);
      const data = image.data;
      for (let i = 0; i < data.length; i += 4) {
        data[i] *= r;
        data[i + 1] *= g;
        data[i + 2] *= b;
      }
      context.putImageData(image, 0, 0);
    }
    output.save();
    output.globalAlpha = layer.opacity;
    output.globalCompositeOperation = compositeOf[layer.blend];
    if (layer.shadow) {
      const radians = (layer.shadow.angle * Math.PI) / 180;
      output.shadowColor = rgba(layer.shadow.color, layer.shadow.alpha);
      output.shadowOffsetX = Math.cos(radians) * layer.shadow.distance * sx * ss;
      output.shadowOffsetY = Math.sin(radians) * layer.shadow.distance * sy * ss;
      output.shadowBlur = layer.shadow.blur * ss;
    }
    output.drawImage(sheet, 0, 0);
    output.restore();
  }

  const small = canvasOf(width, height);
  const smallContext = small.getContext('2d', { willReadFrequently: true })!;
  smallContext.imageSmoothingQuality = 'high';
  smallContext.drawImage(stack, 0, 0, width, height);
  const ink = inkBounds(small);
  if (!ink) return empty;

  const canvas = canvasOf(ink.width + margin.left + margin.right, ink.height + margin.top + margin.bottom);
  canvas.getContext('2d')!.drawImage(small, ink.x, ink.y, ink.width, ink.height, margin.left, margin.top, ink.width, ink.height);
  return {
    codePoint, canvas, width: canvas.width, height: canvas.height,
    xoffset: left + ink.x - margin.left,
    yoffset: base - top + ink.y - margin.top,
    xadvance,
  };
}
