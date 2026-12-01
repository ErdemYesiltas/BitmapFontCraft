import { strToU8, zipSync, type Zippable } from 'fflate';
import { z } from 'zod';
import { exporters } from './bitmap/exporters';
import type { Generated } from './bitmap/generate';
import { bitmapSchema, type BitmapSettings } from './bitmap/settings';
import { loadFonts, type LoadedFont } from './fonts/load';

/** The launcher hands files of at most 32 MB to a tab; leave room for base64 and settings. */
export const documentWarnBytes = 24 * 1024 * 1024;

/**
 * One bitmap font project: its settings and every typeface they draw with, embedded (a tab never sees
 * file paths). Each font file is stored once; `fonts` names the faces, the main one with key `main`,
 * the others with the font key a character style refers to.
 */
const documentSchema = z.strictObject({
  formatVersion: z.literal(2),
  files: z.array(z.strictObject({ name: z.string(), sha256: z.string(), data: z.string() })).min(1),
  fonts: z.array(z.strictObject({ key: z.string(), file: z.number().int().min(0), face: z.number().int().min(0) })).min(1),
  settings: bitmapSchema,
  previewText: z.string(),
});

const MAIN = 'main';

export interface DocumentState {
  font: LoadedFont;
  settings: BitmapSettings;
  previewText: string;
  /** Typefaces by font key, for the ones character styles use. */
  fonts: ReadonlyMap<string, LoadedFont>;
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

/** Opens a document; its typefaces come back as freshly added fonts, the styles' keys rewritten to them. */
export async function openDocument(file: File): Promise<{ font: LoadedFont; fonts: LoadedFont[]; settings: BitmapSettings; previewText: string }> {
  const parsed = documentSchema.parse(JSON.parse(await file.text()));
  const files = await Promise.all(parsed.files.map(async entry => {
    const bytes = fromBase64(entry.data);
    if (await sha256(bytes) !== entry.sha256) throw new Error(entry.name);
    return { name: entry.name, bytes };
  }));
  const keyMap = new Map<string, LoadedFont>();
  for (const entry of parsed.fonts) {
    const source = files[entry.file];
    if (!source) throw new Error(`file ${entry.file}`);
    keyMap.set(entry.key, loadFonts(source.name, source.bytes, { face: entry.face })[0]);
  }
  const font = keyMap.get(MAIN);
  if (!font) throw new Error(MAIN);
  const keyOf = (key: string | null) => {
    const loaded = key ? keyMap.get(key) : undefined;
    return loaded ? `added:${loaded.id}` : null;
  };
  const settings = { ...parsed.settings, overrides: parsed.settings.overrides.map(style => ({ ...style, font: keyOf(style.font) })) };
  return { font, fonts: [...new Set(keyMap.values())], settings, previewText: parsed.previewText };
}

/** Saves the document and returns its size in bytes so the caller can warn about the launcher limit. */
export async function saveDocument(state: DocumentState) {
  const used = new Map<string, LoadedFont>([[MAIN, state.font]]);
  for (const style of state.settings.overrides) {
    const font = style.font ? state.fonts.get(style.font) : undefined;
    if (style.font && font) used.set(style.font, font);
  }
  // A typeface that is no longer loaded cannot be embedded; its style falls back to the main one.
  const settings = { ...state.settings, overrides: state.settings.overrides.map(style => ({ ...style, font: style.font && used.has(style.font) ? style.font : null })) };
  const sources = [...new Set([...used.values()].map(font => font.bytes))];
  const files = await Promise.all(sources.map(async bytes => ({
    name: [...used.values()].find(font => font.bytes === bytes)!.fileName, sha256: await sha256(bytes), data: toBase64(bytes),
  })));
  const fonts = [...used].map(([key, font]) => ({ key, file: sources.indexOf(font.bytes), face: font.face }));
  const contents = JSON.stringify({ formatVersion: 2, files, fonts, settings, previewText: state.previewText });
  download(`${state.settings.name}.bfcraft`, new Blob([contents], { type: 'application/json' }));
  return contents.length;
}

export async function exportZip(name: string, generated: Generated, format: keyof typeof exporters) {
  const exporter = exporters[format];
  const files: Zippable = { [`${name}.${exporter.extension}`]: strToU8(exporter.write(generated.data)) };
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
