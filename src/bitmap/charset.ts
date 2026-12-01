const span = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, index) => from + index);
const chars = (text: string) => Array.from(text, char => char.codePointAt(0)!);

export const presetIds = ['ascii', 'digits', 'digits-symbols', 'latin-1', 'latin-ext-a', 'turkish', 'cyrillic', 'greek'] as const;
export type PresetId = (typeof presetIds)[number];

export const presets: Record<PresetId, number[]> = {
  ascii: span(0x20, 0x7e),
  digits: chars('0123456789'),
  'digits-symbols': chars('0123456789 .,:;+-−×÷=/%()#$€£¥₺'),
  'latin-1': span(0xa0, 0xff),
  'latin-ext-a': span(0x100, 0x17f),
  turkish: chars('ÇçĞğİıÖöŞşÜü'),
  cyrillic: span(0x400, 0x45f),
  greek: [...span(0x391, 0x3a1), ...span(0x3a3, 0x3a9), ...span(0x3b1, 0x3c9)],
};

/** Parses `U+0020-007E, U+00A9, 0x41-0x5A` style ranges. Returns null when a token is not a range. */
export function parseRanges(text: string): number[] | null {
  const result: number[] = [];
  for (const token of text.split(/[\s,]+/).filter(Boolean)) {
    const match = token.match(/^(?:u\+|0x)?([0-9a-f]{1,6})(?:-(?:u\+|0x)?([0-9a-f]{1,6}))?$/i);
    if (!match) return null;
    const from = parseInt(match[1], 16);
    const to = match[2] ? parseInt(match[2], 16) : from;
    if (to < from || to > 0x10ffff || to - from > 0xffff) return null;
    result.push(...span(from, to));
  }
  return result;
}

export function resolveCharset(charset: { presets: readonly PresetId[]; ranges: string; extra: string }) {
  const codePoints = new Set<number>();
  for (const id of charset.presets) for (const codePoint of presets[id]) codePoints.add(codePoint);
  for (const codePoint of parseRanges(charset.ranges) ?? []) codePoints.add(codePoint);
  for (const codePoint of chars(charset.extra)) if (codePoint > 0x1f) codePoints.add(codePoint);
  return [...codePoints].sort((a, b) => a - b);
}

export const hex = (codePoint: number) => 'U+' + codePoint.toString(16).toUpperCase().padStart(4, '0');
