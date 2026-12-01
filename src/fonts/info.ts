import type { Font } from 'fontkit';

export type Embedding = 'installable' | 'restricted' | 'preview' | 'editable' | 'unknown';

// OS/2 fsType: bit 1 restricted, bit 2 preview & print, bit 3 editable, none set = installable.
export function embedding(font: Font): Embedding {
  const fsType = font['OS/2']?.fsType;
  if (!fsType) return 'unknown';
  if (fsType.noEmbedding) return 'restricted';
  if (fsType.viewOnly) return 'preview';
  if (fsType.editable) return 'editable';
  return 'installable';
}

export function fontInfo(font: Font) {
  const name = (key: string) => font.getName(key, 'en') ?? '';
  return {
    family: font.familyName,
    style: font.subfamilyName,
    postscriptName: font.postscriptName,
    version: name('version'),
    designer: name('designer'),
    manufacturer: name('manufacturer'),
    copyright: font.copyright,
    license: name('license'),
    licenseURL: name('licenseURL'),
    format: font.type,
    unitsPerEm: font.unitsPerEm,
    ascent: font.ascent,
    descent: font.descent,
    lineGap: font.lineGap,
    capHeight: font.capHeight,
    xHeight: font.xHeight,
    glyphs: font.numGlyphs,
    characters: font.characterSet.length,
    features: font.availableFeatures,
    axes: Object.keys(font.variationAxes),
    embedding: embedding(font),
  };
}
