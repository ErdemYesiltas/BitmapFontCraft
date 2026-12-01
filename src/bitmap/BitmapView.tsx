import { Maximize, Scan } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { LoadedFont } from '../fonts/load';
import { useT } from '../i18n';
import { hex } from './charset';
import { GenerateError, generate, type Generated } from './generate';
import type { BitmapChar } from './model';
import { PixiStage, type StageControls } from './PixiStage';
import type { BitmapSettings } from './settings';

export type GenerateState = { result: Generated | null; error: string | null; busy: boolean };

/** Regenerates 150 ms after the last change; keeps the previous result on screen meanwhile. */
export function useGenerated(font: LoadedFont | null, settings: BitmapSettings): GenerateState {
  const [state, setState] = useState<GenerateState>({ result: null, error: null, busy: false });
  useEffect(() => {
    if (!font) return;
    let cancelled = false;
    const timer = setTimeout(() => {
      setState(current => ({ ...current, busy: true }));
      generate(font.font, settings).then(
        result => { if (!cancelled) setState({ result, error: null, busy: false }); },
        error => {
          if (!cancelled) setState({ result: null, error: error instanceof GenerateError ? error.code : String(error), busy: false });
        });
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [font, settings]);
  return state;
}

type Backdrop = 'dark' | 'light' | 'checker';

const errorKeys = {
  empty: 'errorEmptyCharset',
  glyphTooLarge: 'errorGlyphTooLarge',
  atlasFull: 'errorAtlasFull',
} as const;

export function BitmapView({ state, text, onText }: { state: GenerateState; text: string; onText(text: string): void }) {
  const t = useT();
  const [backdrop, setBackdrop] = useState<Backdrop>('dark');
  const [hover, setHover] = useState<BitmapChar | null>(null);
  const controls = useRef<StageControls>(null);
  const { result, error } = state;
  return <div className="bitmap">
    <div className="toolbar">
      <input className="grow" value={text} onChange={event => onText(event.currentTarget.value)} placeholder={t('previewPlaceholder')} />
      <select value={backdrop} onChange={event => setBackdrop(event.currentTarget.value as Backdrop)}>
        <option value="dark">{t('backdropDark')}</option>
        <option value="light">{t('backdropLight')}</option>
        <option value="checker">{t('backdropChecker')}</option>
      </select>
      <button type="button" className="icon" title={t('zoomFit')} onClick={() => controls.current?.fit()}><Maximize size={16} /></button>
      <button type="button" className="icon" title={t('zoomActual')} onClick={() => controls.current?.actualSize()}><Scan size={16} /></button>
    </div>
    {error && <p className="notice error">{t(error in errorKeys ? errorKeys[error as keyof typeof errorKeys] : 'errorGenerate')}</p>}
    <div className={`stage ${backdrop}`}>
      <PixiStage result={result} text={text} controls={controls} onHover={setHover} />
    </div>
    <div className="status mono">
      {hover
        ? <>{String.fromCodePoint(hover.id)} {hex(hover.id)} · x {hover.x} y {hover.y} · {hover.width}×{hover.height} ·
          {' '}{t('atlasOffset')} {hover.xoffset},{hover.yoffset} · {t('atlasAdvance')} {hover.xadvance}</>
        : <span className="muted">{state.busy ? t('generating') : t('stageHint')}</span>}
    </div>
  </div>;
}
