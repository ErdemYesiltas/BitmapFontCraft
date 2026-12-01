import { create, type Font } from 'fontkit';

export interface LoadedFont {
  id: string;
  /** Where the bytes came from: a file name, or the PostScript name of an installed font. */
  fileName: string;
  /** Bytes of the whole file; for a collection, `face` picks the font inside it. */
  bytes: Uint8Array<ArrayBuffer>;
  face: number;
  font: Font;
}

export const fontFilePattern = /\.(ttf|otf|woff2?|ttc|otc)$/i;

/**
 * Parses a font file. A collection yields every face unless `pick` names one,
 * by index or by PostScript name (falling back to the first face).
 */
export function loadFonts(fileName: string, bytes: Uint8Array<ArrayBuffer>,
    pick?: { face?: number; postscriptName?: string }): LoadedFont[] {
  const parsed = create(bytes as Buffer);
  const faces = 'fonts' in parsed ? parsed.fonts : [parsed];
  if (!faces.length) throw new Error(fileName);
  let indices = faces.map((_, index) => index);
  if (pick?.face !== undefined) indices = [pick.face];
  else if (pick?.postscriptName) indices = [Math.max(0, faces.findIndex(face => face.postscriptName === pick.postscriptName))];
  return indices.map(face => {
    const font = faces[face];
    if (!font) throw new Error(fileName);
    return { id: crypto.randomUUID(), fileName, bytes, face, font };
  });
}

export const displayName = (font: LoadedFont) =>
  [font.font.familyName, font.font.subfamilyName].filter(Boolean).join(' ') || font.fileName;
