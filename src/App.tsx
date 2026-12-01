import { FileUp, Moon, Save, Search, Sun, SunMoon, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { BitmapInspector } from './bitmap/BitmapInspector';
import { BitmapView, useGenerated } from './bitmap/BitmapView';
import { defaultSettings, type BitmapSettings } from './bitmap/settings';
import { documentWarnBytes, exportZip, isDocumentFile, openDocument, saveDocument } from './document';
import { displayName, fontFilePattern, loadFonts, type LoadedFont } from './fonts/load';
import { detectInstalledSource, listInstalledFonts, type InstalledFont, type InstalledSource } from './fonts/system';
import { I18n, initialLocale, translator, type Locale } from './i18n';

type Theme = 'system' | 'light' | 'dark';
type Message = { kind: 'error' | 'info'; text: string };

const stored = <T extends string>(key: string, allowed: readonly T[], fallback: T): T => {
  try {
    const value = localStorage.getItem(key) as T | null;
    return value && allowed.includes(value) ? value : fallback;
  } catch {
    return fallback;
  }
};
const store = (key: string, value: string) => {
  try { localStorage.setItem(key, value); } catch { /* storage may be unavailable */ }
};
const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function App() {
  const [locale, setLocale] = useState<Locale>(() => stored('bitmapfontcraft.locale', ['en', 'tr'], initialLocale()));
  const [theme, setTheme] = useState<Theme>(() => stored('bitmapfontcraft.theme', ['system', 'light', 'dark'], 'system'));
  const t = useMemo(() => translator(locale), [locale]);
  const [added, setAdded] = useState<LoadedFont[]>([]);
  const [installedSource, setInstalledSource] = useState<InstalledSource | null>(null);
  const [installed, setInstalled] = useState<InstalledFont[] | null>(null);
  const [query, setQuery] = useState('');
  const [font, setFont] = useState<LoadedFont | null>(null);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [settings, setSettings] = useState<BitmapSettings>(defaultSettings);
  const [previewText, setPreviewText] = useState('Hello World 0123456789');
  const [message, setMessage] = useState<Message | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const installedCache = useRef(new Map<string, LoadedFont>());

  const generated = useGenerated(font, settings);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    store('bitmapfontcraft.theme', theme);
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = locale;
    store('bitmapfontcraft.locale', locale);
  }, [locale]);
  useEffect(() => { void detectInstalledSource().then(setInstalledSource); }, []);

  function select(next: LoadedFont, key: string) {
    setFont(next);
    setSelectedKey(key);
  }

  async function openFiles(files: File[]) {
    if (busy || !files.length) return;
    setBusy(true);
    setMessage(null);
    try {
      const documentFile = files.find(file => isDocumentFile(file.name));
      if (documentFile) {
        const state = await openDocument(documentFile);
        setAdded(current => [...current, state.font]);
        select(state.font, `added:${state.font.id}`);
        setSettings(state.settings);
        setPreviewText(state.previewText);
        return;
      }
      const loaded: LoadedFont[] = [];
      const failed = files.filter(file => !fontFilePattern.test(file.name)).map(file => file.name);
      for (const file of files.filter(item => fontFilePattern.test(item.name))) {
        try {
          loaded.push(...loadFonts(file.name, new Uint8Array(await file.arrayBuffer())));
        } catch {
          failed.push(file.name);
        }
      }
      if (loaded.length) {
        setAdded(current => [...current, ...loaded]);
        select(loaded[0], `added:${loaded[0].id}`);
      }
      if (failed.length) setMessage({ kind: 'error', text: t('errorOpen', { files: failed.join(', ') }) });
    } catch (error) {
      setMessage({ kind: 'error', text: t('errorDocument', { reason: reason(error) }) });
    } finally {
      setBusy(false);
    }
  }

  async function pickInstalled(entry: InstalledFont) {
    const cached = installedCache.current.get(entry.key);
    if (cached) return select(cached, entry.key);
    setBusy(true);
    setMessage(null);
    try {
      const loaded = await entry.load();
      installedCache.current.set(entry.key, loaded);
      select(loaded, entry.key);
    } catch (error) {
      setMessage({ kind: 'error', text: t('errorInstalledLoad', { name: entry.postscriptName, reason: reason(error) }) });
    } finally {
      setBusy(false);
    }
  }

  async function showInstalled() {
    if (!installedSource) return;
    setBusy(true);
    try {
      const fonts = await listInstalledFonts(installedSource);
      setInstalled(fonts.sort((a, b) => `${a.family} ${a.style}`.localeCompare(`${b.family} ${b.style}`)));
    } catch (error) {
      setMessage({ kind: 'error', text: t('errorInstalledList', { reason: reason(error) }) });
    } finally {
      setBusy(false);
    }
  }

  // Native listeners on window: StudioCraft delivers project files as a synthetic drop and waits for one.
  const latestOpen = useRef(openFiles);
  latestOpen.current = openFiles;
  useEffect(() => {
    const over = (event: DragEvent) => {
      if (!event.dataTransfer?.types.includes('Files')) return;
      event.preventDefault();
      setDragging(true);
    };
    const leave = (event: DragEvent) => { if (!event.relatedTarget) setDragging(false); };
    const drop = (event: DragEvent) => {
      const files = Array.from(event.dataTransfer?.files ?? []);
      setDragging(false);
      if (!files.length) return;
      event.preventDefault();
      void latestOpen.current(files);
    };
    window.addEventListener('dragover', over);
    window.addEventListener('dragleave', leave);
    window.addEventListener('drop', drop);
    return () => {
      window.removeEventListener('dragover', over);
      window.removeEventListener('dragleave', leave);
      window.removeEventListener('drop', drop);
    };
  }, []);

  function removeAdded(target: LoadedFont) {
    setAdded(current => current.filter(item => item !== target));
    if (target === font) {
      setFont(null);
      setSelectedKey(null);
    }
  }

  async function save() {
    if (!font) return;
    const size = await saveDocument({ font, settings, previewText });
    setMessage(size > documentWarnBytes ? { kind: 'info', text: t('warnLargeDocument') } : null);
  }

  async function exportFont() {
    if (!generated.result) return;
    try {
      await exportZip(settings.name, generated.result);
    } catch (error) {
      setMessage({ kind: 'error', text: t('errorExport', { reason: reason(error) }) });
    }
  }

  const needle = query.trim().toLowerCase();
  const matchesQuery = (text: string) => !needle || text.toLowerCase().includes(needle);
  const addedVisible = added.filter(item => matchesQuery(`${displayName(item)} ${item.fileName}`));
  const installedVisible = installed?.filter(item => matchesQuery(`${item.family} ${item.style} ${item.postscriptName}`));
  const ThemeIcon = theme === 'light' ? Sun : theme === 'dark' ? Moon : SunMoon;

  return <I18n.Provider value={t}>
    <div className={dragging ? 'app dragging' : 'app'} aria-busy={busy}>
      <header className="header">
        <strong className="brand">BitmapFontCraft</strong>
        <button type="button" onClick={() => input.current?.click()} disabled={busy}><FileUp size={16} />{t('open')}</button>
        <button type="button" onClick={() => void save()} disabled={!font}><Save size={16} />{t('save')}</button>
        <span className="spacer" />
        <button type="button" className="icon" title={t('theme')}
          onClick={() => setTheme(theme === 'system' ? 'light' : theme === 'light' ? 'dark' : 'system')}><ThemeIcon size={16} /></button>
        <button type="button" className="icon" onClick={() => setLocale(locale === 'tr' ? 'en' : 'tr')}>{locale.toUpperCase()}</button>
        <input ref={input} type="file" multiple hidden accept=".ttf,.otf,.woff,.woff2,.ttc,.otc,.bfcraft"
          onChange={event => {
            const files = Array.from(event.currentTarget.files ?? []);
            event.currentTarget.value = '';
            void openFiles(files);
          }} />
      </header>
      {message && <div className={`message ${message.kind}`}>
        <span>{message.text}</span>
        <button type="button" className="icon" onClick={() => setMessage(null)}><X size={14} /></button>
      </div>}
      <aside className="fonts">
        <label className="search"><Search size={14} />
          <input value={query} placeholder={t('searchFonts')} onChange={event => setQuery(event.currentTarget.value)} />
        </label>
        <h3>{t('addedFonts')}</h3>
        {added.length === 0 && <p className="hint">{t('dropHint')}</p>}
        <ul>
          {addedVisible.map(item => <li key={item.id} className={selectedKey === `added:${item.id}` ? 'selected' : ''}>
            <button type="button" className="font-name" onClick={() => select(item, `added:${item.id}`)}>
              <span>{displayName(item)}</span>
              <small>{item.fileName}</small>
            </button>
            <button type="button" className="icon" title={t('remove')} onClick={() => removeAdded(item)}><X size={14} /></button>
          </li>)}
        </ul>
        <h3>{t('installedFonts')}</h3>
        {!installedSource && <p className="hint">{t('installedUnavailable')}</p>}
        {installedSource && !installed &&
          <button type="button" className="wide" disabled={busy} onClick={() => void showInstalled()}>{t('installedShow')}</button>}
        {installed?.length === 0 && <p className="hint">{t('installedEmpty')}</p>}
        {installedVisible && <ul>
          {installedVisible.map(item => <li key={item.key} className={selectedKey === item.key ? 'selected' : ''}>
            <button type="button" className="font-name" disabled={busy} onClick={() => void pickInstalled(item)}>
              <span>{item.family}</span>
              <small>{item.style}</small>
            </button>
          </li>)}
        </ul>}
      </aside>
      <main className="main">
        {font ? <BitmapView state={generated} text={previewText} onText={setPreviewText} /> : <div className="empty">
          <h2>{t('emptyTitle')}</h2>
          <p className="muted">{t('emptyBody')}</p>
          <button type="button" className="primary" onClick={() => input.current?.click()}><FileUp size={16} />{t('open')}</button>
        </div>}
      </main>
      <aside className="inspector">
        {font && <BitmapInspector font={font} settings={settings} onChange={setSettings} state={generated}
          onExport={() => void exportFont()} />}
      </aside>
    </div>
  </I18n.Provider>;
}
