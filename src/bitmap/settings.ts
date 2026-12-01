import { z } from 'zod';
import { presetIds } from './charset';

const color = z.string().regex(/^#[0-9a-f]{6}$/i);
const unit = z.number().min(0).max(1);

export const bitmapSchema = z.strictObject({
  name: z.string().min(1).max(120),
  charset: z.strictObject({
    presets: z.array(z.enum(presetIds)),
    ranges: z.string(),
    extra: z.string(),
  }),
  size: z.number().int().min(4).max(512),
  lineSpacing: z.number().min(0.5).max(3),
  supersample: z.union([z.literal(1), z.literal(2), z.literal(4)]),
  /** Vector fill; a gradient runs top to bottom across the font's ascent–descent box, the same for every glyph. */
  fill: z.strictObject({ type: z.enum(['solid', 'gradient']), color, top: color, bottom: color }),
  stroke: z.strictObject({ width: z.number().min(0).max(64), color, join: z.enum(['round', 'miter', 'bevel']) }),
  /** The effects below run as Pixi filters on each finished atlas page. */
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
  kerning: z.boolean(),
  atlas: z.strictObject({
    maxSize: z.union([z.literal(256), z.literal(512), z.literal(1024), z.literal(2048), z.literal(4096)]),
    pot: z.boolean(),
    padding: z.number().int().min(0).max(32),
    spacing: z.number().int().min(0).max(32),
    multiPage: z.boolean(),
  }),
});

export type BitmapSettings = z.infer<typeof bitmapSchema>;

export const defaultSettings: BitmapSettings = {
  name: 'font',
  charset: { presets: ['ascii'], ranges: '', extra: '' },
  size: 48,
  lineSpacing: 1,
  supersample: 2,
  fill: { type: 'solid', color: '#ffffff', top: '#fff3b0', bottom: '#f59e0b' },
  stroke: { width: 0, color: '#1a1f3a', join: 'round' },
  bevel: { enabled: false, thickness: 2, angle: 45, lightColor: '#ffffff', lightAlpha: 0.7, shadowColor: '#000000', shadowAlpha: 0.7 },
  glow: { enabled: false, distance: 8, strength: 2, color: '#ffd166', alpha: 1 },
  shadow: { enabled: false, x: 0, y: 3, blur: 2, color: '#000000', alpha: 0.5 },
  kerning: true,
  atlas: { maxSize: 1024, pot: true, padding: 1, spacing: 1, multiPage: false },
};

export const hasEffects = (settings: BitmapSettings) =>
  settings.bevel.enabled || settings.glow.enabled || settings.shadow.enabled;
