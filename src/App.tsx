import { Hand, Maximize, Move, X, ZoomIn } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { hex } from './bitmap/charset';
import type { BitmapChar } from './bitmap/model';
import { PixiStage, type StageControls, type StageTool } from './bitmap/PixiStage';
import { defaultSettings, type BitmapSettings, type Layer, type Override } from './bitmap/settings';
import { useGenerated } from './bitmap/useGenerated';
import { documentWarnBytes, exportZip, isDocumentFile, openDocument, saveDocument } from './document';
import { displayName, fontFilePattern, loadFonts, type LoadedFont } from './fonts/load';
import { detectInstalledSource, listInstalledFonts, type InstalledFont, type InstalledSource } from './fonts/system';
import { useHistory } from './history';
import { I18n, initialLocale, translator, type Locale, type MessageKey } from './i18n';
import { CharStylesPanel, styleLabel } from './panels/CharStylesPanel';
import { FontsPanel } from './panels/FontsPanel';
import { LayersPanel, layerName } from './panels/LayersPanel';
import { CharacterPanel, CharsetPanel, EffectsPanel, ExportPanel, HistoryPanel } from './panels/StylePanels';

declare global {
  interface Window {
    /** StudioCraft's WebKit host: told whether there are unsaved changes, so closing can ask first. */
    webkit?: { messageHandlers?: { studiocraft?: { postMessage(message: unknown): void } } };
  }
}

type Theme = 'system' | 'light' | 'dark';
type Backdrop = 'dark' | 'light' | 'checker';
type Message = { kind: 'error' | 'info'; text: string };
/** What undo and redo travel through: the settings and the font they are drawn with. */
interface Doc { settings: BitmapSettings; font: LoadedFont | null; fontKey: string | null }

const samples = ['Hello World 0123456789', '1,234.50 €', '0123456789', 'ŞĞİ ÀÉÕ Ñ', 'ЖЁЯ ΩΣ', 'The quick brown fox'];
const mac = /Mac|iPhone|iPad/.test(navigator.platform);
const key = (shortcut: string) => (mac ? shortcut : shortcut.replace('⌘', 'Ctrl+').replace('⇧', 'Shift+'));

const stored = <T extends string>(name: string, allowed: readonly T[], fallback: T): T => {
  try {
    const value = localStorage.getItem(name) as T | null;
    return value && allowed.includes(value) ? value : fallback;
  } catch {
    return fallback;
  }
};
const store = (name: string, value: string) => {
  try { localStorage.setItem(name, value); } catch { /* storage may be unavailable */ }
};
const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));
const NOT_TEXT = new Set(['checkbox', 'radio', 'range', 'color', 'button', 'submit']);
/** Fields that take typed text own every key; other controls only keep the arrows they use. */
const ownsKey = (target: EventTarget | null, key: string) => {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target.tagName === 'TEXTAREA') return true;
  if (target instanceof HTMLInputElement) return !NOT_TEXT.has(target.type) || (target.type === 'range' && key.startsWith('Arrow'));
  return target.tagName === 'SELECT' && key.startsWith('Arrow');
};

interface MenuItem { label: string; shortcut?: string; disabled?: boolean; run(): void }

function MenuBar({ menus }: { menus: { label: string; items: (MenuItem | 'separator')[] }[] }) {
  const [open, setOpen] = useState<number | null>(null);
  const bar = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (open === null) return;
    const close = (event: PointerEvent) => { if (!bar.current?.contains(event.target as Node)) setOpen(null); };
    window.addEventListener('pointerdown', close);
    return () => window.removeEventListener('pointerdown', close);
  }, [open]);
  return <div ref={bar} style={{ display: 'contents' }}>
    {menus.map((menu, index) => <div key={menu.label} className={open === index ? 'menu open' : 'menu'}>
      <button type="button" onClick={() => setOpen(open === index ? null : index)} onPointerEnter={() => open !== null && setOpen(index)}>{menu.label}</button>
      {open === index && <div className="menu-list">
        {menu.items.map((item, at) => item === 'separator' ? <div key={at} className="menu-sep" />
          : <button key={at} type="button" disabled={item.disabled} onClick={() => { setOpen(null); item.run(); }}>
            <span>{item.label}</span>{item.shortcut && <kbd>{key(item.shortcut)}</kbd>}
          </button>)}
      </div>}
    </div>)}
  </div>;
}

function ToolButton({ tool, active, title, onPick, children }: { tool: StageTool; active: boolean; title: string; onPick(tool: StageTool): void; children: ReactNode }) {
  return <button type="button" className={active ? 'active' : ''} title={title} onClick={() => onPick(tool)}>{children}</button>;
}

export function App() {
  const [locale, setLocale] = useState<Locale>(() => stored('bitmapfontcraft.locale', ['en', 'tr'], initialLocale()));
  const [theme, setTheme] = useState<Theme>(() => stored('bitmapfontcraft.theme', ['system', 'light', 'dark'], 'dark'));
  const t = useMemo(() => translator(locale), [locale]);
  const history = useHistory<Doc>({ settings: defaultSettings, font: null, fontKey: null }, t('historyNew'));
  const { settings, font, fontKey } = history.value;
  /** The state last written to disk; anything else is unsaved. */
  const [savedValue, setSavedValue] = useState(() => history.value);
  const dirty = history.value !== savedValue;
  /** A save StudioCraft has yet to confirm: its save panel may still be cancelled. */
  const pendingSave = useRef<{ name: string; value: Doc } | null>(null);
  const change = (patch: Partial<Doc>, label: string) => history.set({ ...history.value, ...patch }, label);
  const setSettings = <K extends keyof BitmapSettings>(field: K, value: BitmapSettings[K], label: string) =>
    change({ settings: { ...settings, [field]: value } }, label);

  const [added, setAdded] = useState<LoadedFont[]>([]);
  const [source, setSource] = useState<InstalledSource | null>(null);
  const [installed, setInstalled] = useState<InstalledFont[] | null>(null);
  const [query, setQuery] = useState('');
  const [previewText, setPreviewText] = useState(samples[0]);
  const [selectedLayer, setSelectedLayer] = useState(settings.recipe.layers.length - 1);
  const [tool, setTool] = useState<StageTool>('hand');
  const [spaceHeld, setSpaceHeld] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [hover, setHover] = useState<BitmapChar | null>(null);
  const [backdrop, setBackdrop] = useState<Backdrop>('dark');
  const [message, setMessage] = useState<Message | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const stage = useRef<StageControls>(null);
  const [installedLoaded, setInstalledLoaded] = useState<ReadonlyMap<string, LoadedFont>>(new Map());
  /** The character style the Fonts and Layers panels edit; null for the main style. */
  const [activeStyle, setActiveStyle] = useState<string | null>(null);
  const moveBase = useRef<Layer['offset'] | null>(null);
  /** Guards opening only: listing installed fonts must never swallow a file StudioCraft delivers meanwhile. */
  const opening = useRef(false);

  /** Every loaded typeface by its font key, so character styles can name them. */
  const registry = useMemo(() => new Map<string, LoadedFont>([
    ...added.map(item => [`added:${item.id}`, item] as const), ...installedLoaded,
  ]), [added, installedLoaded]);
  const style = settings.overrides.find(item => item.id === activeStyle) ?? null;
  // The layers being edited: the picked character style's own, else the main style's.
  const layers = style?.layers ?? settings.recipe.layers;
  const layerIndex = Math.min(selectedLayer, layers.length - 1);
  const generated = useGenerated(font, settings, registry);
  const { result, error } = generated;

  useEffect(() => { document.documentElement.dataset.theme = theme; store('bitmapfontcraft.theme', theme); }, [theme]);
  useEffect(() => { document.documentElement.lang = locale; store('bitmapfontcraft.locale', locale); }, [locale]);
  useEffect(() => {
    void detectInstalledSource().then(found => {
      setSource(found);
      // The StudioCraft bridge needs no permission, so its list can come straight away.
      if (found === 'studiocraft') void listInstalled(found);
    });
  }, []);

  const setStyles = (overrides: Override[], label: string) => change({ settings: { ...settings, overrides } }, label);
  const setLayers = (next: Layer[], label: string, select?: number) => {
    if (style?.layers) {
      setStyles(settings.overrides.map(item => (item === style ? { ...item, layers: next } : item)), `${styleLabel(style, t)} · ${label}`);
    } else {
      change({ settings: { ...settings, recipe: { ...settings.recipe, layers: next } } }, label);
    }
    if (select !== undefined) setSelectedLayer(select);
  };
  const setLayer = (index: number, layer: Layer, label: string) => setLayers(layers.map((item, i) => (i === index ? layer : item)), label);
  const pickFont = (next: LoadedFont, keyName: string) => {
    if (style) {
      setStyles(settings.overrides.map(item => (item === style ? { ...item, font: keyName } : item)),
        `${styleLabel(style, t)} · ${t('historyTypeface', { name: displayName(next) })}`);
    } else {
      change({ font: next, fontKey: keyName }, t('historyTypeface', { name: displayName(next) }));
    }
  };
  /** Clicking an atlas glyph adds it to the picked character style, or takes it out. */
  const toggleStyleChar = (char: BitmapChar) => {
    if (!style) return;
    const symbol = String.fromCodePoint(char.id);
    const chars = [...style.chars];
    const next = chars.includes(symbol) ? chars.filter(item => item !== symbol).join('') : style.chars + symbol;
    setStyles(settings.overrides.map(item => (item === style ? { ...item, chars: next } : item)), `${styleLabel(style, t)} · ${t('charStyleChars')}`);
  };

  async function openFiles(files: File[]) {
    if (opening.current || !files.length) return;
    opening.current = true;
    setBusy(true);
    setMessage(null);
    try {
      const documentFile = files.find(file => isDocumentFile(file.name));
      if (documentFile) {
        const state = await openDocument(documentFile);
        setAdded(current => [...current, ...state.fonts]);
        setActiveStyle(null);
        const opened = { settings: state.settings, font: state.font, fontKey: `added:${state.font.id}` };
        history.reset(opened, t('historyOpened', { name: documentFile.name }));
        setSavedValue(opened);
        setPreviewText(state.previewText);
        setSelectedLayer(state.settings.recipe.layers.length - 1);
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
        pickFont(loaded[0], `added:${loaded[0].id}`);
      }
      if (failed.length) setMessage({ kind: 'error', text: t('errorOpen', { files: failed.join(', ') }) });
    } catch (failure) {
      setMessage({ kind: 'error', text: t('errorDocument', { reason: reason(failure) }) });
    } finally {
      opening.current = false;
      setBusy(false);
    }
  }

  async function listInstalled(from = source) {
    if (!from) return;
    setBusy(true);
    try {
      const fonts = await listInstalledFonts(from);
      setInstalled(fonts.sort((a, b) => `${a.family} ${a.style}`.localeCompare(`${b.family} ${b.style}`)));
    } catch (failure) {
      setMessage({ kind: 'error', text: t('errorInstalledList', { reason: reason(failure) }) });
    } finally {
      setBusy(false);
    }
  }

  async function pickInstalled(entry: InstalledFont) {
    const cached = installedLoaded.get(entry.key);
    if (cached) return pickFont(cached, entry.key);
    setBusy(true);
    setMessage(null);
    try {
      const loaded = await entry.load();
      setInstalledLoaded(current => new Map(current).set(entry.key, loaded));
      pickFont(loaded, entry.key);
    } catch (failure) {
      setMessage({ kind: 'error', text: t('errorInstalledLoad', { name: entry.postscriptName, reason: reason(failure) }) });
    } finally {
      setBusy(false);
    }
  }

  async function save() {
    if (!font) return;
    const value = history.value;
    const size = await saveDocument({ font, settings, previewText, fonts: registry });
    // Inside StudioCraft the save panel can still be cancelled; wait for its answer.
    if (window.webkit?.messageHandlers?.studiocraft) pendingSave.current = { name: `${settings.name}.bfcraft`, value };
    else setSavedValue(value);
    setMessage(size > documentWarnBytes ? { kind: 'info', text: t('warnLargeDocument') } : null);
  }

  async function exportFont() {
    if (!result) return;
    try {
      await exportZip(settings.name, result, settings.bake.format);
    } catch (failure) {
      setMessage({ kind: 'error', text: t('errorExport', { reason: reason(failure) }) });
    }
  }

  const nudge = (dx: number, dy: number) => {
    const layer = layers[layerIndex];
    setLayer(layerIndex, { ...layer, offset: { x: layer.offset.x + dx, y: layer.offset.y + dy } },
      `${layerName(layers, layerIndex, t)} · ${t('sectionOffset')}`);
  };

  // Shortcuts and the drop target live on window: StudioCraft delivers project files as a synthetic drop.
  const latest = useRef({ openFiles, save, exportFont, nudge, history, tool });
  latest.current = { openFiles, save, exportFont, nudge, history, tool };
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
      void latest.current.openFiles(files);
    };
    const down = (event: KeyboardEvent) => {
      const command = event.metaKey || event.ctrlKey;
      const now = latest.current;
      if (ownsKey(event.target, event.key)) return;
      if (command) {
        const handled: Record<string, () => void> = {
          o: () => input.current?.click(),
          s: () => void now.save(),
          e: () => void now.exportFont(),
          z: () => (event.shiftKey ? now.history.redo() : now.history.undo()),
          '0': () => stage.current?.fit(),
          '1': () => stage.current?.actualSize(),
          '=': () => stage.current?.zoomBy(2),
          '+': () => stage.current?.zoomBy(2),
          '-': () => stage.current?.zoomBy(0.5),
        };
        const run = handled[event.key.toLowerCase()];
        if (run) { event.preventDefault(); run(); }
        return;
      }
      if (event.key === ' ') { event.preventDefault(); setSpaceHeld(true); return; }
      const tools: Record<string, StageTool> = { v: 'move', h: 'hand', z: 'zoom' };
      if (tools[event.key.toLowerCase()]) { setTool(tools[event.key.toLowerCase()]); return; }
      const step = event.shiftKey ? 10 : 1;
      const arrows: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
      if (arrows[event.key] && now.tool === 'move') { event.preventDefault(); now.nudge(...arrows[event.key]); }
    };
    const up = (event: KeyboardEvent) => { if (event.key === ' ') setSpaceHeld(false); };
    const saveRequested = () => void latest.current.save();
    const downloaded = (event: Event) => {
      const { name, saved } = (event as CustomEvent<{ name: string; saved: boolean }>).detail;
      const pending = pendingSave.current;
      if (!pending || pending.name !== name) return;
      pendingSave.current = null;
      if (saved) setSavedValue(pending.value);
    };
    window.addEventListener('studiocraft-save', saveRequested);
    window.addEventListener('studiocraft-download', downloaded);
    window.addEventListener('dragover', over);
    window.addEventListener('dragleave', leave);
    window.addEventListener('drop', drop);
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    return () => {
      window.removeEventListener('dragover', over);
      window.removeEventListener('dragleave', leave);
      window.removeEventListener('drop', drop);
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('studiocraft-save', saveRequested);
      window.removeEventListener('studiocraft-download', downloaded);
    };
  }, []);

  // Tell the host (and a plain browser) about unsaved changes, so closing asks first.
  useEffect(() => {
    window.webkit?.messageHandlers?.studiocraft?.postMessage({ dirty });
    if (!dirty) return;
    const leave = (event: BeforeUnloadEvent) => { event.preventDefault(); event.returnValue = ''; };
    window.addEventListener('beforeunload', leave);
    return () => window.removeEventListener('beforeunload', leave);
  }, [dirty]);

  const activeTool: StageTool = spaceHeld ? 'hand' : tool;
  const errorKeys: Record<string, MessageKey> = { empty: 'errorEmptyCharset', glyphTooLarge: 'errorGlyphTooLarge', atlasFull: 'errorAtlasFull' };
  const themeLabel = t(theme === 'system' ? 'themeSystem' : theme === 'light' ? 'themeLight' : 'themeDark');

  return <I18n.Provider value={t}>
    <div className={dragging ? 'app dragging' : 'app'} aria-busy={busy}>
      <header className="menubar">
        <span className="brand"><span className="brand-mark">B</span>BitmapFontCraft</span>
        <MenuBar menus={[
          { label: t('menuFile'), items: [
            { label: t('open'), shortcut: '⌘O', run: () => input.current?.click() },
            { label: t('save'), shortcut: '⌘S', disabled: !font, run: () => void save() },
            'separator',
            { label: t('exportZip'), shortcut: '⌘E', disabled: !result, run: () => void exportFont() },
          ] },
          { label: t('menuEdit'), items: [
            { label: t('undo', { what: history.canUndo ? history.steps[history.index].label : '' }), shortcut: '⌘Z', disabled: !history.canUndo, run: history.undo },
            { label: t('redo', { what: history.canRedo ? history.steps[history.index + 1].label : '' }), shortcut: '⇧⌘Z', disabled: !history.canRedo, run: history.redo },
          ] },
          { label: t('menuView'), items: [
            { label: t('zoomFit'), shortcut: '⌘0', run: () => stage.current?.fit() },
            { label: t('zoomActual'), shortcut: '⌘1', run: () => stage.current?.actualSize() },
            { label: t('zoomIn'), shortcut: '⌘+', run: () => stage.current?.zoomBy(2) },
            { label: t('zoomOut'), shortcut: '⌘-', run: () => stage.current?.zoomBy(0.5) },
            'separator',
            { label: t('themeMenu', { theme: themeLabel }), run: () => setTheme(theme === 'dark' ? 'light' : theme === 'light' ? 'system' : 'dark') },
            { label: t('languageMenu'), run: () => setLocale(locale === 'tr' ? 'en' : 'tr') },
          ] },
        ]} />
        <span className="spacer" />
        <input ref={input} type="file" multiple hidden accept=".ttf,.otf,.woff,.woff2,.ttc,.otc,.bfcraft"
          onChange={event => {
            const files = Array.from(event.currentTarget.files ?? []);
            event.currentTarget.value = '';
            void openFiles(files);
          }} />
      </header>

      <div className="options">
        <span className="tool-badge">{activeTool === 'move' ? <Move size={16} /> : activeTool === 'zoom' ? <ZoomIn size={16} /> : <Hand size={16} />}</span>
        <span className="divider" />
        <label>{t('previewText')}
          <input className="preview-text" value={previewText} onChange={event => setPreviewText(event.currentTarget.value)} />
        </label>
        <select value="" onChange={event => event.currentTarget.value && setPreviewText(event.currentTarget.value)}>
          <option value="">{t('samples')}</option>
          {samples.map(sample => <option key={sample} value={sample}>{sample}</option>)}
        </select>
        <span className="divider" />
        <label>{t('backdrop')}
          <select value={backdrop} onChange={event => setBackdrop(event.currentTarget.value as Backdrop)}>
            <option value="dark">{t('backdropDark')}</option>
            <option value="light">{t('backdropLight')}</option>
            <option value="checker">{t('backdropChecker')}</option>
          </select>
        </label>
        {tool === 'move' && layers[layerIndex] && <>
          <span className="divider" />
          <span className="muted">{layerName(layers, layerIndex, t)} · X {layers[layerIndex].offset.x} · Y {layers[layerIndex].offset.y}</span>
        </>}
      </div>

      <nav className="tools">
        <ToolButton tool="move" active={activeTool === 'move'} title={t('toolMove')} onPick={setTool}><Move size={17} /></ToolButton>
        <ToolButton tool="hand" active={activeTool === 'hand'} title={t('toolHand')} onPick={setTool}><Hand size={17} /></ToolButton>
        <ToolButton tool="zoom" active={activeTool === 'zoom'} title={t('toolZoom')} onPick={setTool}><ZoomIn size={17} /></ToolButton>
        <span className="divider" />
        <button type="button" title={`${t('zoomFit')} (${key('⌘0')})`} onClick={() => stage.current?.fit()}><Maximize size={16} /></button>
        <button type="button" className="ratio" title={`${t('zoomActual')} (${key('⌘1')})`} onClick={() => stage.current?.actualSize()}>1:1</button>
      </nav>

      <main className="document">
        {font ? <>
          <div className="doc-tabs">
            <div className="doc-tab">
              <span>{displayName(font)}{dirty && <span className="unsaved" title={t('unsavedChanges')}> •</span>}</span>
              <span className="muted">@ {Math.round(zoom * 100)}% · {settings.name}.{settings.bake.format === 'xml' ? 'xml' : 'fnt'}</span>
            </div>
          </div>
          {error && <p className="notice error">{t(errorKeys[error] ?? 'errorGenerate')}</p>}
          <div className={`stage ${backdrop}`}>
            <PixiStage result={result} text={previewText} format={settings.bake.format} tool={activeTool} controls={stage}
              onHover={setHover} onZoom={setZoom} onPick={toggleStyleChar}
              onMove={(phase, dx, dy) => {
                const layer = layers[layerIndex];
                if (phase === 'start') moveBase.current = layer.offset;
                else if (phase === 'end') moveBase.current = null;
                else if (moveBase.current) {
                  setLayer(layerIndex, { ...layer, offset: { x: Math.round(moveBase.current.x + dx), y: Math.round(moveBase.current.y + dy) } },
                    `${layerName(layers, layerIndex, t)} · ${t('sectionOffset')}`);
                }
              }} />
          </div>
        </> : <div className="empty">
          <h2>{t('emptyTitle')}</h2>
          <p>{t('emptyBody')}</p>
          <button type="button" className="primary" onClick={() => input.current?.click()}>{t('open')}</button>
        </div>}
      </main>

      <footer className="status">
        <span className="zoom-readout">{Math.round(zoom * 100)}%</span>
        {result && <span>{result.data.common.scaleW}×{result.data.common.scaleH} · {t('statsPages', { count: result.pages.length })} ·
          {' '}{t('statsGlyphs', { count: result.data.chars.length })} · {t('statsKerning', { count: result.data.kernings.length })} ·
          {' '}{t('statsFill', { percent: Math.round(result.fill * 100) })}</span>}
        {result && result.missing.length > 0 && <span className="warn-text">{t('statusMissing', { count: result.missing.length })}</span>}
        <span className="spacer" />
        {hover
          ? <span className="hover mono">{String.fromCodePoint(hover.id)} {hex(hover.id)} · {hover.x},{hover.y} · {hover.width}×{hover.height} ·
            {' '}{t('atlasOffset')} {hover.xoffset},{hover.yoffset} · {t('atlasAdvance')} {hover.xadvance}</span>
          : <span>{generated.busy ? t('generating') : result ? t('generatedIn', { ms: result.ms }) : ''}</span>}
      </footer>

      <aside className="dock">
        <FontsPanel added={added} installed={installed} source={source} selectedKey={style ? style.font ?? fontKey : fontKey} query={query} busy={busy}
          target={style ? styleLabel(style, t) : null} onClearTarget={() => setActiveStyle(null)}
          onQuery={setQuery} onPickAdded={item => pickFont(item, `added:${item.id}`)}
          onRemove={item => {
            setAdded(current => current.filter(other => other !== item));
            if (item === font) change({ font: null, fontKey: null }, t('historyTypefaceRemoved'));
          }}
          onPickInstalled={item => void pickInstalled(item)} onListInstalled={() => void listInstalled()} onOpen={() => input.current?.click()} />
        <CharacterPanel recipe={settings.recipe} onChange={(recipe, label) => setSettings('recipe', recipe, label)} />
        <CharStylesPanel styles={settings.overrides} active={style?.id ?? null} fonts={registry} mainFont={font}
          mainLayers={settings.recipe.layers}
          onActivate={id => { setActiveStyle(id); setSelectedLayer(Number.MAX_SAFE_INTEGER); }}
          onChange={(overrides, label, activate) => {
            setStyles(overrides, label);
            if (activate !== undefined) setActiveStyle(activate);
          }} />
        <LayersPanel layers={layers} selected={layerIndex} onSelect={setSelectedLayer} onChange={setLayers}
          target={style?.layers ? styleLabel(style, t) : null} />
        <EffectsPanel effects={settings.effects} onChange={(effects, label) => setSettings('effects', effects, label)} />
        <CharsetPanel charset={settings.charset} result={result} onChange={(charset, label) => setSettings('charset', charset, label)} />
        {font && <ExportPanel font={font} settings={settings} result={result}
          onName={name => setSettings('name', name, t('fieldName'))}
          onBake={(bake, label) => setSettings('bake', bake, label)} onExport={() => void exportFont()} />}
        <HistoryPanel steps={history.steps} index={history.index} onGo={history.go} />
      </aside>

      {message && <div className={`message ${message.kind}`}>
        <span>{message.text}</span>
        <button type="button" className="icon quiet" onClick={() => setMessage(null)}><X size={14} /></button>
      </div>}
    </div>
  </I18n.Provider>;
}
