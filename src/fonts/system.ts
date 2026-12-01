import { loadFonts, type LoadedFont } from './load';

/** A font installed on this computer, listed by name; its bytes are read only when it is picked. */
export interface InstalledFont {
  key: string;
  family: string;
  style: string;
  postscriptName: string;
  load(): Promise<LoadedFont>;
}

/**
 * Where installed fonts come from:
 * - `studiocraft`: the StudioCraft asset server lists them at `__system-fonts/index.json`
 *   and serves each file at `__system-fonts/<id>` (launcher bridge, see DESIGN.md §2.3).
 * - `browser`: the Local Font Access API (Chromium only; WebKit has none). Asks for permission.
 */
export type InstalledSource = 'studiocraft' | 'browser';

interface BridgeEntry { id: string; family: string; style: string; postscriptName: string }

interface LocalFontData {
  family: string;
  style: string;
  postscriptName: string;
  blob(): Promise<Blob>;
}

declare global {
  interface Window { queryLocalFonts?: () => Promise<LocalFontData[]> }
}

const bridgeIndex = '__system-fonts/index.json';

export async function detectInstalledSource(): Promise<InstalledSource | null> {
  try {
    const response = await fetch(bridgeIndex, { method: 'HEAD' });
    if (response.ok) return 'studiocraft';
  } catch { /* no bridge */ }
  return typeof window.queryLocalFonts === 'function' ? 'browser' : null;
}

const bytesOf = async (response: Response | Blob) => new Uint8Array(await response.arrayBuffer());

export async function listInstalledFonts(source: InstalledSource): Promise<InstalledFont[]> {
  if (source === 'studiocraft') {
    const response = await fetch(bridgeIndex);
    if (!response.ok) throw new Error(`${response.status}`);
    const entries = (await response.json()) as BridgeEntry[];
    return entries.map(entry => ({
      key: `studiocraft:${entry.id}`,
      family: entry.family,
      style: entry.style,
      postscriptName: entry.postscriptName,
      async load() {
        const file = await fetch(`__system-fonts/${encodeURIComponent(entry.id)}`);
        if (!file.ok) throw new Error(`${file.status}`);
        return loadFonts(entry.postscriptName, await bytesOf(file), { postscriptName: entry.postscriptName })[0];
      },
    }));
  }
  const fonts = await window.queryLocalFonts!();
  return fonts.map(data => ({
    key: `browser:${data.postscriptName}`,
    family: data.family,
    style: data.style,
    postscriptName: data.postscriptName,
    async load() {
      return loadFonts(data.postscriptName, await bytesOf(await data.blob()), { postscriptName: data.postscriptName })[0];
    },
  }));
}
