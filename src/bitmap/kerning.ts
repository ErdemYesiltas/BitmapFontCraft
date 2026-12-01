import type { Font } from 'fontkit';

/**
 * Above this many characters the pair count makes per-pair layout too slow for live preview.
 * Measured: 319 characters (~100k pairs) stalled the main thread for ~1.2 s in Chromium.
 */
export const kerningLimit = 320;

/** Font-unit kerning per ordered pair (`first * 0x110000 + second`), kept across charset edits. */
const cache = new WeakMap<Font, Map<number, number>>();

/** Kerning in font units for every ordered pair of the given code points, taken from shaping (GPOS or kern). */
export function kerningPairs(font: Font, codePoints: number[]) {
  let known = cache.get(font);
  if (!known) cache.set(font, known = new Map());
  const pairs: [number, number, number][] = [];
  for (const first of codePoints) {
    const advance = font.glyphForCodePoint(first).advanceWidth;
    for (const second of codePoints) {
      const key = first * 0x110000 + second;
      let amount = known.get(key);
      if (amount === undefined) {
        const run = font.layout(String.fromCodePoint(first, second));
        // A ligature collapses the pair into one glyph; bitmap fonts cannot express that.
        amount = run.positions.length === 2 ? run.positions[0].xAdvance - advance : 0;
        known.set(key, amount);
      }
      if (amount) pairs.push([first, second, amount]);
    }
  }
  return pairs;
}
