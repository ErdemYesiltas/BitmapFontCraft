import { useEffect, useRef, useState } from 'react';
import { cssFamily, type LoadedFont } from '../fonts/load';
import { useT, type MessageKey } from '../i18n';

const sizes = [12, 14, 16, 20, 24, 32, 40, 48, 64, 80, 96];
const samples: MessageKey[] = ['samplePangramEn', 'samplePangramTr', 'sampleDigits', 'sampleAlphabet'];

export function PreviewView({ font, text, onText }: { font: LoadedFont; text: string; onText(text: string): void }) {
  const t = useT();
  return <div className="preview">
    <div className="toolbar">
      <input className="grow" value={text} onChange={event => onText(event.currentTarget.value)} placeholder={t('previewPlaceholder')} />
      <select value="" onChange={event => event.currentTarget.value && onText(t(event.currentTarget.value as MessageKey))}>
        <option value="">{t('samples')}</option>
        {samples.map(key => <option key={key} value={key}>{t(key)}</option>)}
      </select>
    </div>
    {!font.family && <p className="notice">{t('previewUnavailable')}</p>}
    <div className="scroll">
      <MetricsCanvas font={font} text={text} />
      <div className="waterfall">
        {sizes.map(size => <div key={size} className="waterfall-row">
          <span className="muted">{size}</span>
          <div style={{ fontFamily: cssFamily(font), fontSize: size }}>{text}</div>
        </div>)}
      </div>
    </div>
  </div>;
}

const metricSize = 120;
const labelWidth = 170;

function MetricsCanvas({ font, text }: { font: LoadedFont; text: string }) {
  const t = useT();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [width, setWidth] = useState(0);

  useEffect(() => {
    const element = canvas.current!;
    const observer = new ResizeObserver(([entry]) => setWidth(Math.floor(entry.contentRect.width)));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const element = canvas.current!;
    const { font: face } = font;
    const scale = metricSize / face.unitsPerEm;
    const top = 16;
    const baseline = top + face.ascent * scale;
    const height = Math.ceil(baseline - face.descent * scale + 16);
    const ratio = devicePixelRatio;
    element.width = width * ratio;
    element.height = height * ratio;
    element.style.height = `${height}px`;
    const context = element.getContext('2d')!;
    context.scale(ratio, ratio);
    const style = getComputedStyle(element);
    const lines: [MessageKey, number][] = [
      ['metricAscender', face.ascent],
      ['metricCapHeight', face.capHeight],
      ['metricXHeight', face.xHeight],
      ['metricBaseline', 0],
      ['metricDescender', face.descent],
    ];
    context.font = '11px system-ui';
    for (const [key, value] of lines) {
      if (!value && key !== 'metricBaseline') continue;
      const y = Math.round(baseline - value * scale) + 0.5;
      context.strokeStyle = style.getPropertyValue(key === 'metricBaseline' ? '--accent' : '--line');
      context.beginPath();
      context.moveTo(0, y);
      context.lineTo(width, y);
      context.stroke();
      context.fillStyle = style.getPropertyValue('--muted');
      context.fillText(`${t(key)} ${value}`, width - labelWidth + 8, y - 3);
    }
    if (font.family) {
      context.beginPath();
      context.rect(0, 0, width - labelWidth, height);
      context.clip();
      context.fillStyle = style.getPropertyValue('--text');
      context.font = `${metricSize}px ${cssFamily(font)}`;
      context.fillText(text.split('\n')[0].slice(0, 24) || 'Hamburgefonstiv', 8, baseline);
    }
  }, [font, text, width, t]);

  return <canvas ref={canvas} className="metrics" />;
}
