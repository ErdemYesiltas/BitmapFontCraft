import type { BitmapFontData, Exporter } from '../model';

const attr = (value: string) => value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
/** The character itself as a comment, for people reading the file; `--` may not appear in one. */
const note = (id: number) => {
  const char = String.fromCodePoint(id);
  return id < 0x21 || char === '-' ? '' : `<!-- ${char} -->`;
};

/** AngelCode BMFont XML, the form most engines' loaders read (PixiJS, Phaser, three.js loaders, …). */
function write(data: BitmapFontData) {
  const { info, common } = data;
  const lines = [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<font>',
    `  <info face="${attr(info.face)}" size="${info.size}" bold="${info.bold ? 1 : 0}" italic="${info.italic ? 1 : 0}" charset="" unicode="1" ` +
      `stretchH="100" smooth="1" aa="1" padding="${info.padding.join(',')}" spacing="${info.spacing.join(',')}" outline="0"/>`,
    `  <common lineHeight="${common.lineHeight}" base="${common.base}" scaleW="${common.scaleW}" scaleH="${common.scaleH}" ` +
      `pages="${data.pages.length}" packed="0" alphaChnl="0" redChnl="4" greenChnl="4" blueChnl="4"/>`,
    '  <pages>',
    ...data.pages.map(page => `    <page id="${page.id}" file="${attr(page.file)}"/>`),
    '  </pages>',
    `  <chars count="${data.chars.length}">`,
    ...data.chars.map(char =>
      `    <char id="${char.id}" x="${char.x}" y="${char.y}" width="${char.width}" height="${char.height}" ` +
      `xoffset="${char.xoffset}" yoffset="${char.yoffset}" xadvance="${char.xadvance}" page="${char.page}" chnl="15"/>${note(char.id)}`),
    '  </chars>',
  ];
  if (data.kernings.length) {
    lines.push(`  <kernings count="${data.kernings.length}">`);
    for (const pair of data.kernings) lines.push(`    <kerning first="${pair.first}" second="${pair.second}" amount="${pair.amount}"/>`);
    lines.push('  </kernings>');
  }
  lines.push('</font>');
  return lines.join('\n') + '\n';
}

export const bmfontXml: Exporter = { id: 'bmfont-xml', extension: 'xml', write };
