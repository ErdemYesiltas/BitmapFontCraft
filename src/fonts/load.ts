import { create, type Font } from 'fontkit';

export interface LoadedFont {
  id: string;
  fileName: string;
  /** Bytes of the whole file; for a collection, `face` picks the font inside it. */
  bytes: Uint8Array<ArrayBuffer>;
  face: number;
  font: Font;
  /** CSS family registered with `document.fonts`, or null when the browser rejected the font. */
  family: string | null;
}

export const fontFilePattern = /\.(ttf|otf|woff2?|ttc|otc)$/i;

export async function loadFonts(fileName: string, bytes: Uint8Array<ArrayBuffer>, onlyFace?: number): Promise<LoadedFont[]> {
  const parsed = create(bytes as Buffer);
  const faces = 'fonts' in parsed ? parsed.fonts : [parsed];
  if (!faces.length) throw new Error(fileName);
  const indices = onlyFace === undefined ? faces.map((_, index) => index) : [onlyFace];
  return Promise.all(indices.map(async face => {
    const font = faces[face];
    if (!font) throw new Error(fileName);
    const id = crypto.randomUUID();
    // Browsers only load the first face of a collection, so later faces get no CSS preview.
    const family = face === 0 ? await register(`fc-${id}`, bytes) : null;
    return { id, fileName, bytes, face, font, family };
  }));
}

async function register(family: string, bytes: Uint8Array<ArrayBuffer>) {
  try {
    const face = await new FontFace(family, bytes).load();
    document.fonts.add(face);
    return family;
  } catch {
    return null;
  }
}

export function unloadFont(font: LoadedFont) {
  for (const face of document.fonts) {
    if (face.family === font.family || face.family === `"${font.family}"`) document.fonts.delete(face);
  }
}

export const cssFamily = (font: LoadedFont) => font.family ? `"${font.family}", LastResort` : 'LastResort';

export const displayName = (font: LoadedFont) =>
  [font.font.familyName, font.font.subfamilyName].filter(Boolean).join(' ') || font.fileName;
