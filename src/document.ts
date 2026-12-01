import { strToU8, zipSync, type Zippable } from 'fflate';
import { z } from 'zod';
import { bmfontText } from './bitmap/exporters/bmfontText';
import type { Generated } from './bitmap/generate';
import { bitmapSchema, type BitmapSettings } from './bitmap/settings';
import { loadFonts, type LoadedFont } from './fonts/load';

/** The launcher hands files of at most 32 MB to a tab; leave room for base64 and settings. */
export const documentWarnBytes = 24 * 1024 * 1024;

/** One bitmap font project: the source font file (embedded, a tab never sees file paths) and its settings. */
const documentSchema = z.strictObject({
  formatVersion: z.literal(1),
  font: z.strictObject({ name: z.string(), face: z.number().int().min(0), sha256: z.string(), data: z.string() }),
  settings: bitmapSchema,
  previewText: z.string(),
});

export interface DocumentState {
  font: LoadedFont;
  settings: BitmapSettings;
  previewText: string;
}

function toBase64(bytes: Uint8Array) {
  let binary = '';
  for (let index = 0; index < bytes.length; index += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000));
  }
  return btoa(binary);
}

const fromBase64 = (data: string) => Uint8Array.from(atob(data), char => char.charCodeAt(0));

async function sha256(bytes: Uint8Array<ArrayBuffer>) {
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  return Array.from(digest, byte => byte.toString(16).padStart(2, '0')).join('');
}

export const isDocumentFile = (name: string) => /\.bfcraft$/i.test(name);

export async function openDocument(file: File): Promise<DocumentState> {
  const parsed = documentSchema.parse(JSON.parse(await file.text()));
  const bytes = fromBase64(parsed.font.data);
  if (await sha256(bytes) !== parsed.font.sha256) throw new Error(parsed.font.name);
  const [font] = loadFonts(parsed.font.name, bytes, { face: parsed.font.face });
  return { font, settings: parsed.settings, previewText: parsed.previewText };
}

/** Saves the document and returns its size in bytes so the caller can warn about the launcher limit. */
export async function saveDocument(state: DocumentState) {
  const { font } = state;
  const contents = JSON.stringify({
    formatVersion: 1,
    font: { name: font.fileName, face: font.face, sha256: await sha256(font.bytes), data: toBase64(font.bytes) },
    settings: state.settings,
    previewText: state.previewText,
  });
  download(`${state.settings.name}.bfcraft`, new Blob([contents], { type: 'application/json' }));
  return contents.length;
}

export async function exportZip(name: string, generated: Generated) {
  const files: Zippable = { [`${name}.${bmfontText.extension}`]: strToU8(bmfontText.write(generated.data)) };
  for (const [index, page] of generated.pages.entries()) {
    const blob = await new Promise<Blob | null>(resolve => page.toBlob(resolve, 'image/png'));
    if (!blob) throw new Error(generated.data.pages[index].file);
    // PNG is already compressed.
    files[generated.data.pages[index].file] = [new Uint8Array(await blob.arrayBuffer()), { level: 0 }];
  }
  download(`${name}.zip`, new Blob([zipSync(files) as Uint8Array<ArrayBuffer>], { type: 'application/zip' }));
}

function download(filename: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
