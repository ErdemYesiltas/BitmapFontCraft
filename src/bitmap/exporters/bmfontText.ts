import type { BitmapFontData, Exporter } from '../model';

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

export const bmfontText: Exporter = { id: 'bmfont-text', extension: 'fnt', write };
