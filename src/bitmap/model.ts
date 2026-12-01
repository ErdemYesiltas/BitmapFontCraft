/** Engine-neutral bitmap font description. Every exporter writes and reads this shape. */
export interface BitmapFontData {
  info: {
    face: string;
    size: number;
    bold: boolean;
    italic: boolean;
    padding: [number, number, number, number];
    spacing: [number, number];
  };
  common: { lineHeight: number; base: number; scaleW: number; scaleH: number };
  pages: { id: number; file: string }[];
  chars: BitmapChar[];
  kernings: { first: number; second: number; amount: number }[];
}

export interface BitmapChar {
  id: number;
  x: number;
  y: number;
  width: number;
  height: number;
  xoffset: number;
  yoffset: number;
  xadvance: number;
  page: number;
}

export interface Exporter {
  id: string;
  extension: string;
  write(data: BitmapFontData): string;
  read(source: string): BitmapFontData;
}
