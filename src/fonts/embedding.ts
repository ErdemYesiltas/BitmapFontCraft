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
