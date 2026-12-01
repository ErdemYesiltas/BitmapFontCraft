import { z } from 'zod';
import { presetIds } from './charset';

const color = z.string().regex(/^#[0-9a-f]{6}$/i);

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
  fill: z.strictObject({ color }),
  stroke: z.strictObject({ width: z.number().min(0).max(64), color, join: z.enum(['round', 'miter', 'bevel']) }),
  shadow: z.strictObject({
    enabled: z.boolean(),
    x: z.number().min(-64).max(64),
    y: z.number().min(-64).max(64),
    blur: z.number().min(0).max(64),
    color,
    alpha: z.number().min(0).max(1),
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
  fill: { color: '#ffffff' },
  stroke: { width: 0, color: '#1a1f3a', join: 'round' },
  shadow: { enabled: false, x: 0, y: 3, blur: 4, color: '#000000', alpha: 0.5 },
  kerning: true,
  atlas: { maxSize: 1024, pot: true, padding: 1, spacing: 1, multiPage: false },
};
