import { strToU8, zipSync, type Zippable } from 'fflate';
import { z } from 'zod';
import { bmfontText } from './bitmap/exporters/bmfontText';
import type { Generated } from './bitmap/generate';
import { bitmapSchema, type BitmapSettings } from './bitmap/settings';
import { loadFonts, type LoadedFont } from './fonts/load';

/** The launcher hands files of at most 32 MB to a tab; leave room for base64 and settings. */
export const documentWarnBytes = 24 * 1024 * 1024;

const documentSchema = z.strictObject({
  formatVersion: z.literal(1),
  /** Each font file once; collection faces point into it, so a TTC is not stored per face. */
  files: z.array(z.strictObject({ name: z.string(), sha256: z.string(), data: z.string() })),
  fonts: z.array(z.strictObject({ file: z.number().int().min(0), face: z.number().int().min(0) })),
  selected: z.number().int().min(0),
  bitmap: bitmapSchema,
  preview: z.strictObject({ text: z.string(), bitmapText: z.string() }),
});

export interface DocumentState {
  fonts: LoadedFont[];
  selected: number;
  bitmap: BitmapSettings;
  preview: { text: string; bitmapText: string };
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

export const isDocumentFile = (name: string) => /\.fontcraft$/i.test(name);

export async function openDocument(file: File): Promise<DocumentState> {
  const parsed = documentSchema.parse(JSON.parse(await file.text()));
  const files = await Promise.all(parsed.files.map(async entry => {
    const bytes = fromBase64(entry.data);
    if (await sha256(bytes) !== entry.sha256) throw new Error(entry.name);
    return { name: entry.name, bytes };
  }));
  const fonts = await Promise.all(parsed.fonts.map(async ({ file, face }) => {
    const source = files[file];
    if (!source) throw new Error(`file ${file}`);
    return (await loadFonts(source.name, source.bytes, face))[0];
  }));
  return { fonts, selected: Math.min(parsed.selected, Math.max(fonts.length - 1, 0)), bitmap: parsed.bitmap, preview: parsed.preview };
}

/** Saves the document and returns its size in bytes so the caller can warn about the launcher limit. */
export async function saveDocument(state: DocumentState) {
  // Faces loaded from one file share its byte array.
  const sources = [...new Set(state.fonts.map(font => font.bytes))];
  const files = await Promise.all(sources.map(async bytes => ({
    name: state.fonts.find(font => font.bytes === bytes)!.fileName, sha256: await sha256(bytes), data: toBase64(bytes),
  })));
  const fonts = state.fonts.map(font => ({ file: sources.indexOf(font.bytes), face: font.face }));
  const contents = JSON.stringify({ formatVersion: 1, files, fonts, selected: state.selected, bitmap: state.bitmap, preview: state.preview });
  download(`${state.bitmap.name}.fontcraft`, new Blob([contents], { type: 'application/json' }));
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
