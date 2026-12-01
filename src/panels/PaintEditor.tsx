import { X } from 'lucide-react';
import { useRef, useState } from 'react';
import type { Gradient, Paint } from '../bitmap/settings';
import { useT } from '../i18n';
import { Field, NumberField, PercentField } from '../ui/fields';

/** `#rrggbbaa` → its colour and alpha. */
export function splitColor(color: string) {
  return { rgb: color.slice(0, 7), alpha: color.length === 9 ? parseInt(color.slice(7, 9), 16) / 255 : 1 };
}
export const joinColor = (rgb: string, alpha: number) =>
  alpha >= 1 ? rgb : rgb + Math.round(Math.max(0, alpha) * 255).toString(16).padStart(2, '0');

/** A paint as CSS, for swatches and the gradient bar. */
export function cssPaint(paint: Paint | null, angle?: number) {
  if (!paint) return 'transparent';
  if (typeof paint === 'string') return paint;
  const stops = [...paint.stops].sort((a, b) => a[0] - b[0]).map(([offset, color]) => `${color} ${Math.round(offset * 100)}%`);
  return `linear-gradient(${angle ?? paint.angle + 90}deg, ${stops.join(', ')})`;
}

const firstColor = (paint: Paint) => (typeof paint === 'string' ? paint : paint.stops[0]?.[1] ?? '#ffffff');

export function ColorAlphaField({ label, value, onChange }: { label: string; value: string; onChange(value: string): void }) {
  const { rgb, alpha } = splitColor(value);
  return <>
    <Field label={label}>
      <span className="swatch">
        <input type="color" value={rgb} onChange={event => onChange(joinColor(event.currentTarget.value, alpha))} />
        <code>{value.toUpperCase()}</code>
      </span>
    </Field>
    <PercentField label="" value={alpha} onChange={next => onChange(joinColor(rgb, next))} />
  </>;
}

/** None / colour (with alpha) / linear gradient with draggable stops, like a fill picker. */
export function PaintEditor({ paint, allowNone, onChange }: {
  paint: Paint | null; allowNone: boolean; onChange(paint: Paint | null): void;
}) {
  const t = useT();
  const kind = paint === null ? 'none' : typeof paint === 'string' ? 'color' : 'gradient';
  const toKind = (next: 'none' | 'color' | 'gradient') => {
    if (next === kind) return;
    if (next === 'none') onChange(null);
    else if (next === 'color') onChange(paint ? firstColor(paint) : '#ffffff');
    else onChange({ angle: 90, stops: [[0, paint ? firstColor(paint) : '#ffffff'], [1, '#808080']] });
  };
  return <>
    <div className="field">
      <span className="field-label">{t('paintKind')}</span>
      <span className="segmented">
        {allowNone && <button type="button" className={kind === 'none' ? 'on' : ''} onClick={() => toKind('none')}>{t('paintNone')}</button>}
        <button type="button" className={kind === 'color' ? 'on' : ''} onClick={() => toKind('color')}>{t('paintColor')}</button>
        <button type="button" className={kind === 'gradient' ? 'on' : ''} onClick={() => toKind('gradient')}>{t('paintGradient')}</button>
      </span>
    </div>
    {typeof paint === 'string' && <ColorAlphaField label={t('paintColor')} value={paint} onChange={onChange} />}
    {paint && typeof paint !== 'string' && <GradientEditor gradient={paint} onChange={onChange} />}
  </>;
}

function GradientEditor({ gradient, onChange }: { gradient: Gradient; onChange(gradient: Gradient): void }) {
  const t = useT();
  const bar = useRef<HTMLDivElement>(null);
  const [picked, setPicked] = useState(0);
  const index = Math.min(picked, gradient.stops.length - 1);
  const stop = gradient.stops[index];
  const setStops = (stops: Gradient['stops']) => onChange({ ...gradient, stops });
  const offsetAt = (clientX: number) => {
    const box = bar.current!.getBoundingClientRect();
    return Math.round(Math.min(1, Math.max(0, (clientX - box.left) / box.width)) * 100) / 100;
  };
  return <>
    <div ref={bar} className="gradient-bar" style={{ background: cssPaint(gradient, 90) }}
      onPointerDown={event => {
        if (event.target !== bar.current || gradient.stops.length >= 16) return;
        const offset = offsetAt(event.clientX);
        const nearest = [...gradient.stops].sort((a, b) => Math.abs(a[0] - offset) - Math.abs(b[0] - offset))[0];
        setStops([...gradient.stops, [offset, nearest[1]]]);
        setPicked(gradient.stops.length);
      }}>
      {gradient.stops.map(([offset, color], at) => <span key={at} className={at === index ? 'gradient-stop on' : 'gradient-stop'}
        style={{ left: `${offset * 100}%`, background: color }}
        onPointerDown={event => {
          event.stopPropagation();
          setPicked(at);
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={event => {
          if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
          setStops(gradient.stops.map((item, i) => (i === at ? [offsetAt(event.clientX), item[1]] : item)));
        }} />)}
    </div>
    {stop && <div className="field">
      <span className="field-label">{t('gradientStop', { at: Math.round(stop[0] * 100) })}</span>
      <span className="swatch">
        <input type="color" value={splitColor(stop[1]).rgb}
          onChange={event => setStops(gradient.stops.map((item, i) =>
            (i === index ? [item[0], joinColor(event.currentTarget.value, splitColor(item[1]).alpha)] : item)))} />
        <button type="button" className="icon quiet" title={t('gradientRemoveStop')} disabled={gradient.stops.length <= 2}
          onClick={() => { setStops(gradient.stops.filter((_, i) => i !== index)); setPicked(0); }}><X size={12} /></button>
      </span>
    </div>}
    {stop && <PercentField label={t('gradientStopAlpha')} value={splitColor(stop[1]).alpha}
      onChange={alpha => setStops(gradient.stops.map((item, i) => (i === index ? [item[0], joinColor(splitColor(item[1]).rgb, alpha)] : item)))} />}
    <div className="field">
      <span className="field-label">{t('gradientAngle')}</span>
      <span className="segmented">
        {[90, 0, 45, -45].map(angle => <button key={angle} type="button" className={gradient.angle === angle ? 'on' : ''}
          onClick={() => onChange({ ...gradient, angle })}>{angle}°</button>)}
      </span>
    </div>
    <NumberField label="" value={gradient.angle} min={-180} max={180} unit="°" onChange={angle => onChange({ ...gradient, angle })} />
  </>;
}
