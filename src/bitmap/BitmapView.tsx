import { useEffect, useMemo, useRef, useState } from 'react';
import { useT } from '../i18n';
import { hex } from './charset';
import { bmfontText } from './exporters/bmfontText';
import { GenerateError, generate, type Generated } from './generate';
import type { BitmapChar, BitmapFontData } from './model';
import { drawText, measureText } from './render';
import type { BitmapSettings } from './settings';
import type { LoadedFont } from '../fonts/load';

export type GenerateState = { result: Generated | null; error: string | null };

/** Regenerates 150 ms after the last change; keeps the previous result on screen meanwhile. */
export function useGenerated(font: LoadedFont | null, settings: BitmapSettings, active: boolean): GenerateState {
  const [state, setState] = useState<GenerateState>({ result: null, error: null });
  useEffect(() => {
    if (!font || !active) return;
    const timer = setTimeout(() => {
      try {
        setState({ result: generate(font.font, settings), error: null });
      } catch (error) {
        setState({ result: null, error: error instanceof GenerateError ? error.code : String(error) });
      }
    }, 150);
    return () => clearTimeout(timer);
  }, [font, settings, active]);
  return state;
}

type Backdrop = 'dark' | 'light' | 'checker';

export function BitmapView({ state, text, onText }: { state: GenerateState; text: string; onText(text: string): void }) {
  const t = useT();
  const [zoom, setZoom] = useState(1);
  const [backdrop, setBackdrop] = useState<Backdrop>('dark');
  const { result, error } = state;
  // Preview what the exported file says, not the in-memory data: write it, read it back, draw that.
  const written = useMemo(() => (result ? bmfontText.read(bmfontText.write(result.data)) : null), [result]);
  return <div className="bitmap">
    <div className="toolbar">
      <input className="grow" value={text} onChange={event => onText(event.currentTarget.value)} placeholder={t('previewPlaceholder')} />
      <select value={zoom} onChange={event => setZoom(Number(event.currentTarget.value))}>
        {[0.5, 1, 2, 4].map(value => <option key={value} value={value}>{value * 100}%</option>)}
      </select>
      <select value={backdrop} onChange={event => setBackdrop(event.currentTarget.value as Backdrop)}>
        <option value="dark">{t('backdropDark')}</option>
        <option value="light">{t('backdropLight')}</option>
        <option value="checker">{t('backdropChecker')}</option>
      </select>
    </div>
    {error && <p className="notice error">{t(error === 'empty' ? 'errorEmptyCharset'
      : error === 'glyphTooLarge' ? 'errorGlyphTooLarge' : error === 'atlasFull' ? 'errorAtlasFull' : 'errorGenerate')}</p>}
    {result && written && <div className="scroll">
      <div className={`stage ${backdrop}`}>
        <TextCanvas data={written} pages={result.pages} text={text} zoom={zoom} />
      </div>
      {result.data.pages.map((page, index) =>
        <AtlasCanvas key={page.file} file={page.file} canvas={result.pages[index]}
          chars={written.chars.filter(char => char.page === index)} zoom={zoom} backdrop={backdrop} />)}
    </div>}
  </div>;
}

function TextCanvas({ data, pages, text, zoom }: { data: BitmapFontData; pages: HTMLCanvasElement[]; text: string; zoom: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const element = canvas.current!;
    const margin = 16;
    const { width, height } = measureText(data, text);
    const ratio = devicePixelRatio;
    element.width = Math.ceil((width + margin * 2) * zoom * ratio);
    element.height = Math.ceil((height + margin * 2) * zoom * ratio);
    element.style.width = `${(width + margin * 2) * zoom}px`;
    const context = element.getContext('2d')!;
    context.imageSmoothingEnabled = zoom * ratio < 1;
    context.scale(zoom * ratio, zoom * ratio);
    drawText(context, data, pages, text, margin, margin);
  }, [data, pages, text, zoom]);
  return <canvas ref={canvas} className="pixel" />;
}

function AtlasCanvas({ file, canvas: page, chars, zoom, backdrop }: {
  file: string; canvas: HTMLCanvasElement; chars: BitmapChar[]; zoom: number; backdrop: Backdrop;
}) {
  const t = useT();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [hover, setHover] = useState<BitmapChar | null>(null);
  useEffect(() => {
    const element = canvas.current!;
    const ratio = devicePixelRatio;
    element.width = page.width * zoom * ratio;
    element.height = page.height * zoom * ratio;
    element.style.width = `${page.width * zoom}px`;
    const context = element.getContext('2d')!;
    context.imageSmoothingEnabled = false;
    context.scale(zoom * ratio, zoom * ratio);
    context.drawImage(page, 0, 0);
    if (hover) {
      context.strokeStyle = '#ff3b8b';
      context.lineWidth = 1 / zoom;
      context.strokeRect(hover.x, hover.y, hover.width, hover.height);
    }
  }, [page, zoom, hover]);
  return <div className="atlas">
    <div className="atlas-head">
      <strong>{file}</strong>
      <span className="muted">{page.width}×{page.height}</span>
      {hover && <span className="mono">
        {String.fromCodePoint(hover.id)} {hex(hover.id)} · x {hover.x} y {hover.y} · {hover.width}×{hover.height} ·
        {' '}{t('atlasOffset')} {hover.xoffset},{hover.yoffset} · {t('atlasAdvance')} {hover.xadvance}
      </span>}
    </div>
    <div className={`stage ${backdrop}`}>
      <canvas ref={canvas} className="pixel"
        onMouseLeave={() => setHover(null)}
        onMouseMove={event => {
          const box = event.currentTarget.getBoundingClientRect();
          const x = (event.clientX - box.left) / zoom;
          const y = (event.clientY - box.top) / zoom;
          setHover(chars.find(char => x >= char.x && y >= char.y && x < char.x + char.width && y < char.y + char.height) ?? null);
        }} />
    </div>
  </div>;
}
