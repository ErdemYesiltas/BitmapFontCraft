import type { BitmapChar, BitmapFontData, Exporter } from '../model';

const flag = (value: boolean) => (value ? 1 : 0);
const quoted = (value: string) => `"${value.replace(/["\r\n]/g, '')}"`;

function write(data: BitmapFontData) {
  const { info, common } = data;
  const lines = [
    `info face=${quoted(info.face)} size=${info.size} bold=${flag(info.bold)} italic=${flag(info.italic)} charset="" unicode=1 ` +
      `stretchH=100 smooth=1 aa=1 padding=${info.padding.join(',')} spacing=${info.spacing.join(',')} outline=0`,
    `common lineHeight=${common.lineHeight} base=${common.base} scaleW=${common.scaleW} scaleH=${common.scaleH} ` +
      `pages=${data.pages.length} packed=0 alphaChnl=0 redChnl=0 greenChnl=0 blueChnl=0`,
    ...data.pages.map(page => `page id=${page.id} file=${quoted(page.file)}`),
    `chars count=${data.chars.length}`,
    ...data.chars.map(char =>
      `char id=${char.id} x=${char.x} y=${char.y} width=${char.width} height=${char.height} ` +
      `xoffset=${char.xoffset} yoffset=${char.yoffset} xadvance=${char.xadvance} page=${char.page} chnl=15`),
  ];
  if (data.kernings.length) {
    lines.push(`kernings count=${data.kernings.length}`);
    for (const pair of data.kernings) lines.push(`kerning first=${pair.first} second=${pair.second} amount=${pair.amount}`);
  }
  return lines.join('\n') + '\n';
}

function read(source: string): BitmapFontData {
  const data: BitmapFontData = {
    info: { face: '', size: 0, bold: false, italic: false, padding: [0, 0, 0, 0], spacing: [0, 0] },
    common: { lineHeight: 0, base: 0, scaleW: 0, scaleH: 0 },
    pages: [],
    chars: [],
    kernings: [],
  };
  for (const line of source.split(/\r?\n/)) {
    const tag = line.match(/^(\w+)/)?.[1];
    if (!tag) continue;
    const fields: Record<string, string> = {};
    for (const [, key, raw, text] of line.matchAll(/(\w+)=("([^"]*)"|\S+)/g)) fields[key] = text ?? raw;
    const number = (key: string) => Number(fields[key] ?? 0);
    const list = (key: string) => (fields[key] ?? '').split(',').map(Number);
    if (tag === 'info') {
      const padding = list('padding');
      const spacing = list('spacing');
      data.info = {
        face: fields.face ?? '', size: Math.abs(number('size')), bold: number('bold') === 1, italic: number('italic') === 1,
        padding: [padding[0] ?? 0, padding[1] ?? 0, padding[2] ?? 0, padding[3] ?? 0],
        spacing: [spacing[0] ?? 0, spacing[1] ?? 0],
      };
    } else if (tag === 'common') {
      data.common = { lineHeight: number('lineHeight'), base: number('base'), scaleW: number('scaleW'), scaleH: number('scaleH') };
    } else if (tag === 'page') {
      data.pages.push({ id: number('id'), file: fields.file ?? '' });
    } else if (tag === 'char') {
      const char: BitmapChar = {
        id: number('id'), x: number('x'), y: number('y'), width: number('width'), height: number('height'),
        xoffset: number('xoffset'), yoffset: number('yoffset'), xadvance: number('xadvance'), page: number('page'),
      };
      data.chars.push(char);
    } else if (tag === 'kerning') {
      data.kernings.push({ first: number('first'), second: number('second'), amount: number('amount') });
    }
  }
  return data;
}

export const bmfontText: Exporter = { id: 'bmfont-text', extension: 'fnt', write, read };
