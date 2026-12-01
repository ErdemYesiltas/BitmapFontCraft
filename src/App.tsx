import { FileUp, Grid3x3, Image, Moon, Save, Sun, SunMoon, Type, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { BitmapInspector } from './bitmap/BitmapInspector';
import { BitmapView, useGenerated } from './bitmap/BitmapView';
import { defaultSettings, type BitmapSettings } from './bitmap/settings';
import { documentWarnBytes, exportZip, isDocumentFile, openDocument, saveDocument } from './document';
import { displayName, fontFilePattern, loadFonts, unloadFont, type LoadedFont } from './fonts/load';
import { GlyphDetail, GlyphGrid } from './glyphs/GlyphGrid';
import { I18n, initialLocale, translator, type Locale } from './i18n';
import { FontInfo } from './preview/FontInfo';
import { PreviewView } from './preview/PreviewView';

type Mode = 'preview' | 'glyphs' | 'bitmap';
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

export function App() {
  const [locale, setLocale] = useState<Locale>(() => stored('fontcraft.locale', ['en', 'tr'], initialLocale()));
  const [theme, setTheme] = useState<Theme>(() => stored('fontcraft.theme', ['system', 'light', 'dark'], 'system'));
  const t = useMemo(() => translator(locale), [locale]);
  const [fonts, setFonts] = useState<LoadedFont[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [mode, setMode] = useState<Mode>('preview');
  const [glyph, setGlyph] = useState<number | null>(null);
  const [bitmap, setBitmap] = useState<BitmapSettings>(defaultSettings);
  const [previewText, setPreviewText] = useState(() => t('samplePangramEn'));
  const [bitmapText, setBitmapText] = useState('Hello World 0123456789');
  const [message, setMessage] = useState<Message | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const font = fonts.find(item => item.id === selectedId) ?? fonts[0] ?? null;
  const generated = useGenerated(font, bitmap, mode === 'bitmap');

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    store('fontcraft.theme', theme);
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = locale;
    store('fontcraft.locale', locale);
  }, [locale]);

  async function openFiles(files: File[]) {
    if (busy || !files.length) return;
    setBusy(true);
    setMessage(null);
    try {
      const documentFile = files.find(file => isDocumentFile(file.name));
      if (documentFile) {
        if (fonts.length && !window.confirm(t('confirmReplace'))) return;
        const state = await openDocument(documentFile);
        fonts.forEach(unloadFont);
        setFonts(state.fonts);
        setSelectedId(state.fonts[state.selected]?.id ?? null);
        setBitmap(state.bitmap);
        setPreviewText(state.preview.text);
        setBitmapText(state.preview.bitmapText);
        setMode('bitmap');
        return;
      }
      const fontFiles = files.filter(file => fontFilePattern.test(file.name));
      const failed = files.filter(file => !fontFilePattern.test(file.name)).map(file => file.name);
      const loaded: LoadedFont[] = [];
      for (const file of fontFiles) {
        try {
          loaded.push(...await loadFonts(file.name, new Uint8Array(await file.arrayBuffer())));
        } catch {
          failed.push(file.name);
        }
      }
      if (loaded.length) {
        setFonts(current => [...current, ...loaded]);
        setSelectedId(loaded[0].id);
        setGlyph(null);
      }
      if (failed.length) setMessage({ kind: 'error', text: t('errorOpen', { files: failed.join(', ') }) });
    } catch (error) {
      setMessage({ kind: 'error', text: t('errorDocument', { reason: error instanceof Error ? error.message : String(error) }) });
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

  function removeFont(target: LoadedFont) {
    unloadFont(target);
    setFonts(current => current.filter(item => item !== target));
    if (target.id === font?.id) setGlyph(null);
  }

  async function save() {
    if (!font) return;
    const size = await saveDocument({
      fonts, selected: fonts.indexOf(font), bitmap, preview: { text: previewText, bitmapText },
    });
    setMessage(size > documentWarnBytes ? { kind: 'info', text: t('warnLargeDocument') } : null);
  }

  async function exportFont() {
    if (!generated.result) return;
    try {
      await exportZip(bitmap.name, generated.result);
    } catch (error) {
      setMessage({ kind: 'error', text: t('errorExport', { reason: error instanceof Error ? error.message : String(error) }) });
    }
  }

  const ThemeIcon = theme === 'light' ? Sun : theme === 'dark' ? Moon : SunMoon;
  const tabs: { id: Mode; label: string; icon: typeof Type }[] = [
    { id: 'preview', label: t('modePreview'), icon: Type },
    { id: 'glyphs', label: t('modeGlyphs'), icon: Grid3x3 },
    { id: 'bitmap', label: t('modeBitmap'), icon: Image },
  ];

  return <I18n.Provider value={t}>
    <div className={dragging ? 'app dragging' : 'app'}>
      <header className="header">
        <strong className="brand">FontCraft</strong>
        <button type="button" onClick={() => input.current?.click()} disabled={busy}><FileUp size={16} />{t('open')}</button>
        <button type="button" onClick={() => void save()} disabled={!font}><Save size={16} />{t('save')}</button>
        <nav className="tabs">
          {tabs.map(tab => <button key={tab.id} type="button" className={mode === tab.id ? 'tab active' : 'tab'}
            onClick={() => setMode(tab.id)}><tab.icon size={16} />{tab.label}</button>)}
        </nav>
        <button type="button" className="icon" title={t('theme')}
          onClick={() => setTheme(theme === 'system' ? 'light' : theme === 'light' ? 'dark' : 'system')}><ThemeIcon size={16} /></button>
        <button type="button" className="icon" onClick={() => setLocale(locale === 'tr' ? 'en' : 'tr')}>{locale.toUpperCase()}</button>
        <input ref={input} type="file" multiple hidden accept=".ttf,.otf,.woff,.woff2,.ttc,.otc,.fontcraft"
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
        <h3>{t('fonts')}</h3>
        <ul>
          {fonts.map(item => <li key={item.id} className={item.id === font?.id ? 'selected' : ''}>
            <button type="button" className="font-name" onClick={() => { setSelectedId(item.id); setGlyph(null); }}>
              <span>{displayName(item)}</span>
              <small>{item.fileName}</small>
            </button>
            <button type="button" className="icon" title={t('remove')} onClick={() => removeFont(item)}><X size={14} /></button>
          </li>)}
        </ul>
        <p className="drop-hint">{t('dropHint')}</p>
      </aside>
      <main className="main">
        {!font ? <div className="empty">
          <h2>{t('emptyTitle')}</h2>
          <p className="muted">{t('emptyBody')}</p>
          <button type="button" className="primary" onClick={() => input.current?.click()}><FileUp size={16} />{t('open')}</button>
        </div> : mode === 'preview' ? <PreviewView font={font} text={previewText} onText={setPreviewText} />
          : mode === 'glyphs' ? <GlyphGrid font={font} selected={glyph} onSelect={setGlyph} />
          : <BitmapView state={generated} text={bitmapText} onText={setBitmapText} />}
      </main>
      <aside className="inspector">
        {font && (mode === 'preview' ? <FontInfo font={font} />
          : mode === 'glyphs' ? <GlyphDetail font={font} codePoint={glyph}
              onAddToBitmap={char => setBitmap(current => current.charset.extra.includes(char) ? current
                : { ...current, charset: { ...current.charset, extra: current.charset.extra + char } })} />
          : <BitmapInspector settings={bitmap} onChange={setBitmap} state={generated} onExport={() => void exportFont()} />)}
      </aside>
    </div>
  </I18n.Provider>;
}
