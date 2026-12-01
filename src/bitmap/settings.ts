import { z } from 'zod';
import { presetIds, studioLocales } from './charset';

/** `#rrggbb` or `#rrggbbaa`. */
const color = z.string().regex(/^#([0-9a-f]{6}|[0-9a-f]{8})$/i);
const unit = z.number().min(0).max(1);

export const blendModes = [
  'normal', 'add', 'multiply', 'screen', 'overlay', 'darken', 'lighten',
  'color-dodge', 'color-burn', 'hard-light', 'soft-light', 'difference',
] as const;
export type BlendMode = (typeof blendModes)[number];

/** A linear gradient: `angle` in degrees (90 = top to bottom, 0 = left to right), stops sorted by offset. */
export const gradientSchema = z.strictObject({
  angle: z.number().min(-360).max(360),
  stops: z.array(z.tuple([unit, color])).min(1).max(16),
});
export const paintSchema = z.union([color, gradientSchema]);
export type Paint = z.infer<typeof paintSchema>;
export type Gradient = z.infer<typeof gradientSchema>;

/**
 * One layer of the lettering, drawn bottom first. Within a layer the stroke goes under the fill:
 * `center` shows half its width outside the outline, `outside` the whole width outside,
 * `inside` the whole width inside the outline, drawn over the fill.
 */
export const layerSchema = z.strictObject({
  name: z.string().max(60).optional(),
  visible: z.boolean(),
  fill: paintSchema.nullable(),
  stroke: z.strictObject({
    width: z.number().min(0).max(200),
    paint: paintSchema,
    align: z.enum(['center', 'outside', 'inside']),
  }).nullable(),
  offset: z.strictObject({ x: z.number().min(-500).max(500), y: z.number().min(-500).max(500) }),
  /** Angle in degrees, 90 = straight down. */
  shadow: z.strictObject({
    color,
    alpha: unit,
    angle: z.number().min(-360).max(360),
    distance: z.number().min(0).max(500),
    blur: z.number().min(0).max(500),
  }).nullable(),
  opacity: unit,
  blend: z.enum(blendModes),
  tint: color.nullable(),
});
export type Layer = z.infer<typeof layerSchema>;

export const recipeSchema = z.strictObject({
  font: z.strictObject({
    size: z.number().min(1).max(1000),
    scaleX: z.number().min(0.1).max(10),
    scaleY: z.number().min(0.1).max(10),
    letterSpacing: z.number().min(-200).max(200),
    lineSpacing: z.number().min(0.5).max(3),
  }),
  layers: z.array(layerSchema).min(1).max(24),
  /** Gradients span the font's line box (same band in every glyph) or each glyph's own box. */
  gradientBox: z.enum(['line', 'glyph']),
});
export type Recipe = z.infer<typeof recipeSchema>;

export const charsetSchema = z.strictObject({
  presets: z.array(z.enum(presetIds)),
  ranges: z.string(),
  chars: z.string(),
  digits: z.boolean(),
  /** ` .,-+−()/` plus every locale's own digits, group and decimal signs. */
  separators: z.boolean(),
  /** A–Z, so a currency can always fall back to its ISO code. */
  isoLetters: z.boolean(),
  currencies: z.enum(['none', 'all', 'list']),
  currencyList: z.string(),
  locales: z.string(),
});
export type CharsetSettings = z.infer<typeof charsetSchema>;

export const bakeSchema = z.strictObject({
  /** Multiplies size, spacing, offsets, strokes, shadows and effects. */
  scale: z.number().min(0.1).max(4),
  supersample: z.union([z.literal(1), z.literal(2), z.literal(4)]),
  /** Pixels between packed glyphs. */
  padding: z.number().int().min(0).max(32),
  /** Edge pixels repeated around each glyph, so filtering never samples a neighbour. */
  extrude: z.number().int().min(0).max(8),
  kerning: z.boolean(),
  maxSize: z.union([z.literal(256), z.literal(512), z.literal(1024), z.literal(2048), z.literal(4096)]),
  pot: z.boolean(),
  multiPage: z.boolean(),
  format: z.enum(['xml', 'text']),
});

/** Whole-glyph effects, run as Pixi filters on each finished atlas page. */
export const effectsSchema = z.strictObject({
  bevel: z.strictObject({
    enabled: z.boolean(),
    thickness: z.number().min(1).max(16),
    angle: z.number().min(0).max(360),
    lightColor: color,
    lightAlpha: unit,
    shadowColor: color,
    shadowAlpha: unit,
  }),
  glow: z.strictObject({
    enabled: z.boolean(),
    distance: z.number().int().min(1).max(32),
    strength: z.number().min(0).max(10),
    color,
    alpha: unit,
  }),
  shadow: z.strictObject({
    enabled: z.boolean(),
    x: z.number().min(-64).max(64),
    y: z.number().min(-64).max(64),
    blur: z.number().min(0).max(32),
    color,
    alpha: unit,
  }),
});
export type Effects = z.infer<typeof effectsSchema>;

/**
 * A character style: its characters drawn with another typeface, their own layers, or adjusted.
 * When a character is in several, the last one wins. `font` is a font key, null for the main typeface;
 * `layers` null means the main layers. Size scale, offset and advance apply on top.
 */
export const overrideSchema = z.strictObject({
  id: z.string().min(1).max(64),
  name: z.string().max(60).optional(),
  chars: z.string().max(4000),
  font: z.string().max(400).nullable(),
  layers: z.array(layerSchema).min(1).max(24).nullable(),
  scale: z.number().min(0.1).max(10),
  offset: z.strictObject({ x: z.number().min(-500).max(500), y: z.number().min(-500).max(500) }),
  advance: z.number().min(-500).max(500),
});
export type Override = z.infer<typeof overrideSchema>;

export const newOverride = (chars = ''): Override => ({
  id: crypto.randomUUID(), chars, font: null, layers: null, scale: 1, offset: { x: 0, y: 0 }, advance: 0,
});

export const bitmapSchema = z.strictObject({
  name: z.string().min(1).max(120),
  recipe: recipeSchema,
  overrides: z.array(overrideSchema).max(32),
  charset: charsetSchema,
  bake: bakeSchema,
  effects: effectsSchema,
});
export type BitmapSettings = z.infer<typeof bitmapSchema>;

export const newLayer = (): Layer => ({
  visible: true, fill: '#ffffff', stroke: null, offset: { x: 0, y: 0 }, shadow: null, opacity: 1, blend: 'normal', tint: null,
});

export const defaultSettings: BitmapSettings = {
  name: 'font',
  overrides: [],
  recipe: {
    font: { size: 64, scaleX: 1, scaleY: 1, letterSpacing: 0, lineSpacing: 1 },
    layers: [{ ...newLayer(), stroke: { width: 6, paint: '#1a1a1a', align: 'center' } }],
    gradientBox: 'line',
  },
  charset: {
    presets: ['ascii'], ranges: '', chars: '', digits: true, separators: true, isoLetters: false,
    currencies: 'none', currencyList: 'EUR, USD, GBP, TRY', locales: studioLocales.join(', '),
  },
  bake: { scale: 1, supersample: 2, padding: 2, extrude: 1, kerning: true, maxSize: 2048, pot: true, multiPage: false, format: 'xml' },
  effects: {
    bevel: { enabled: false, thickness: 2, angle: 45, lightColor: '#ffffff', lightAlpha: 0.7, shadowColor: '#000000', shadowAlpha: 0.7 },
    glow: { enabled: false, distance: 8, strength: 2, color: '#ffd166', alpha: 1 },
    shadow: { enabled: false, x: 0, y: 3, blur: 2, color: '#000000', alpha: 0.5 },
  },
};

export const hasEffects = (effects: Effects) => effects.bevel.enabled || effects.glow.enabled || effects.shadow.enabled;

/** The bake scale applied to every length, the way a recipe is baked at another size. */
export function scaleRecipe(recipe: Recipe, scale: number): Recipe {
  if (scale === 1) return recipe;
  return {
    ...recipe,
    font: { ...recipe.font, size: recipe.font.size * scale, letterSpacing: recipe.font.letterSpacing * scale },
    layers: recipe.layers.map(layer => ({
      ...layer,
      offset: { x: layer.offset.x * scale, y: layer.offset.y * scale },
      stroke: layer.stroke && { ...layer.stroke, width: layer.stroke.width * scale },
      shadow: layer.shadow && { ...layer.shadow, distance: layer.shadow.distance * scale, blur: layer.shadow.blur * scale },
    })),
  };
}

export function scaleEffects(effects: Effects, scale: number): Effects {
  if (scale === 1) return effects;
  return {
    bevel: { ...effects.bevel, thickness: Math.max(1, effects.bevel.thickness * scale) },
    glow: { ...effects.glow, distance: Math.max(1, Math.round(effects.glow.distance * scale)) },
    shadow: { ...effects.shadow, x: effects.shadow.x * scale, y: effects.shadow.y * scale, blur: effects.shadow.blur * scale },
  };
}
