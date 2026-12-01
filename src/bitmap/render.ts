import type { BitmapFontData } from './model';

/**
 * Lays text out the way a typical BMFont consumer does: each char image at pen + offset,
 * pen advanced by xadvance plus the pair's kerning, lines stepped by lineHeight.
 * Characters missing from the font are skipped.
 */
export function measureText(data: BitmapFontData, text: string) {
  const chars = new Map(data.chars.map(char => [char.id, char]));
  const kerning = new Map(data.kernings.map(pair => [`${pair.first},${pair.second}`, pair.amount]));
  const lines = text.split('\n');
  let width = 0;
  const layout = lines.map((line, row) => {
    let pen = 0;
    let previous: number | undefined;
    const glyphs = [];
    for (const symbol of line) {
      const id = symbol.codePointAt(0)!;
      const char = chars.get(id);
      if (!char) {
        previous = undefined;
        continue;
      }
      if (previous !== undefined) pen += kerning.get(`${previous},${id}`) ?? 0;
      glyphs.push({ char, x: pen + char.xoffset, y: row * data.common.lineHeight + char.yoffset });
      pen += char.xadvance;
      previous = id;
    }
    width = Math.max(width, pen);
    return glyphs;
  });
  return { width, height: lines.length * data.common.lineHeight, glyphs: layout.flat() };
}

export function drawText(context: CanvasRenderingContext2D, data: BitmapFontData, pages: CanvasImageSource[],
    text: string, x: number, y: number) {
  for (const { char, x: gx, y: gy } of measureText(data, text).glyphs) {
    const page = pages[char.page];
    if (!page || !char.width || !char.height) continue;
    context.drawImage(page, char.x, char.y, char.width, char.height, x + gx, y + gy, char.width, char.height);
  }
}
