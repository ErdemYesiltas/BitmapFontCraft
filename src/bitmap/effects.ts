import { autoDetectRenderer, CanvasSource, RenderTexture, Sprite, Texture, type Filter, type Renderer } from 'pixi.js';
import { BevelFilter } from 'pixi-filters/bevel';
import { DropShadowFilter } from 'pixi-filters/drop-shadow';
import { GlowFilter } from 'pixi-filters/glow';
import type { Effects } from './settings';

export interface Margins { left: number; right: number; top: number; bottom: number }

let shared: Promise<Renderer> | null = null;

/** One offscreen WebGL renderer for every effects pass. */
const renderer = () => (shared ??= autoDetectRenderer({
  preference: 'webgl', width: 1, height: 1, backgroundAlpha: 0, antialias: false,
}));

/** Order matters: bevel shapes the glyph, glow surrounds it, the shadow is cast by both. */
function filters(effects: Effects): Filter[] {
  const { bevel, glow, shadow } = effects;
  const list: Filter[] = [];
  if (bevel.enabled) {
    list.push(new BevelFilter({
      thickness: bevel.thickness, rotation: bevel.angle,
      lightColor: bevel.lightColor, lightAlpha: bevel.lightAlpha,
      shadowColor: bevel.shadowColor, shadowAlpha: bevel.shadowAlpha,
    }));
  }
  if (glow.enabled) {
    list.push(new GlowFilter({
      distance: glow.distance, outerStrength: glow.strength, innerStrength: 0, color: glow.color, alpha: glow.alpha, quality: 0.2,
    }));
  }
  if (shadow.enabled) {
    list.push(new DropShadowFilter({
      offset: { x: shadow.x, y: shadow.y }, blur: shadow.blur, color: shadow.color, alpha: shadow.alpha, quality: 4,
    }));
  }
  return list;
}

/**
 * Pixels an effect can reach past the outline, per side. Glyph images reserve this much,
 * so one filter pass over a whole atlas page never bleeds one glyph into another.
 */
export function effectMargins(effects: Effects): Margins {
  const { bevel, glow, shadow } = effects;
  const around = (glow.enabled ? glow.distance : 0) + (bevel.enabled ? 1 : 0);
  const cast = (offset: number) => (shadow.enabled ? Math.max(0, offset) + shadow.blur * 2 + 2 : 0);
  return {
    left: around + cast(-shadow.x),
    right: around + cast(shadow.x),
    top: around + cast(-shadow.y),
    bottom: around + cast(shadow.y),
  };
}

/** Runs the enabled effects over an atlas page and returns the result as a new canvas. */
export async function applyEffects(page: HTMLCanvasElement, effects: Effects): Promise<HTMLCanvasElement> {
  const gl = await renderer();
  const texture = new Texture({ source: new CanvasSource({ resource: page }) });
  const sprite = new Sprite(texture);
  const list = filters(effects);
  sprite.filters = list;
  const target = RenderTexture.create({ width: page.width, height: page.height });
  try {
    gl.render({ container: sprite, target, clear: true });
    return gl.extract.canvas(target) as HTMLCanvasElement;
  } finally {
    sprite.destroy();
    texture.destroy(true);
    target.destroy(true);
    for (const filter of list) filter.destroy();
  }
}
