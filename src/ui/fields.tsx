import { ChevronDown, ChevronRight } from 'lucide-react';
import { useRef, useState, type ReactNode } from 'react';

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
const snap = (value: number, step: number) => Number((Math.round(value / step) * step).toFixed(4));

export function Field({ label, children }: { label: ReactNode; children: ReactNode }) {
  return <label className="field"><span className="field-label">{label}</span>{children}</label>;
}

/**
 * A number with a scrubby label: drag the label sideways to change the value (Shift ×10),
 * or type into the box. Typed values apply live while in range and are clamped on blur or Enter.
 */
export function NumberField({ label, value, min, max, step = 1, unit, onChange }: {
  label: string; value: number; min: number; max: number; step?: number; unit?: string; onChange(value: number): void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const scrub = useRef<{ x: number; value: number } | null>(null);
  const commit = () => {
    const next = Number(draft);
    if (draft !== null && draft.trim() !== '' && Number.isFinite(next)) onChange(clamp(next, min, max));
    setDraft(null);
  };
  return <div className="field">
    <span className="field-label scrub"
      onPointerDown={event => {
        scrub.current = { x: event.clientX, value };
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={event => {
        if (!scrub.current) return;
        const delta = (event.clientX - scrub.current.x) / 2;
        onChange(clamp(snap(scrub.current.value + delta * step * (event.shiftKey ? 10 : 1), step), min, max));
      }}
      onPointerUp={() => { scrub.current = null; }}>{label}</span>
    <span className="number">
      <input type="number" value={draft ?? value} min={min} max={max} step={step}
        onChange={event => {
          const text = event.currentTarget.value;
          const next = Number(text);
          setDraft(text);
          if (text.trim() !== '' && Number.isFinite(next) && next >= min && next <= max) onChange(next);
        }}
        onBlur={commit}
        onKeyDown={event => { if (event.key === 'Enter') commit(); }} />
      {unit && <em>{unit}</em>}
    </span>
  </div>;
}

/** 0–1 opacity shown as a percentage with a slider, like a layer style's opacity row. */
export function PercentField({ label, value, onChange }: { label: string; value: number; onChange(value: number): void }) {
  return <div className="field">
    <span className="field-label">{label}</span>
    <span className="slider">
      <input type="range" min={0} max={100} value={Math.round(value * 100)}
        onChange={event => onChange(event.currentTarget.valueAsNumber / 100)} />
      <NumberBox value={Math.round(value * 100)} min={0} max={100} onChange={next => onChange(next / 100)} />
      <em>%</em>
    </span>
  </div>;
}

function NumberBox({ value, min, max, onChange }: { value: number; min: number; max: number; onChange(value: number): void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    const next = Number(draft);
    if (draft !== null && draft.trim() !== '' && Number.isFinite(next)) onChange(clamp(next, min, max));
    setDraft(null);
  };
  return <input type="number" value={draft ?? value} min={min} max={max}
    onChange={event => setDraft(event.currentTarget.value)} onBlur={commit}
    onKeyDown={event => { if (event.key === 'Enter') commit(); }} />;
}

export function ColorField({ label, value, onChange }: { label: string; value: string; onChange(value: string): void }) {
  return <Field label={label}>
    <span className="swatch">
      <input type="color" value={value} onChange={event => onChange(event.currentTarget.value)} />
      <code>{value.toUpperCase()}</code>
    </span>
  </Field>;
}

export function CheckField({ label, checked, onChange }: { label: string; checked: boolean; onChange(value: boolean): void }) {
  return <label className="check">
    <input type="checkbox" checked={checked} onChange={event => onChange(event.currentTarget.checked)} />
    <span>{label}</span>
  </label>;
}

export function SelectField<T extends string | number>({ label, value, options, onChange }: {
  label: string; value: T; options: readonly { value: T; label: string }[]; onChange(value: T): void;
}) {
  return <Field label={label}>
    <select value={String(value)}
      onChange={event => onChange(options.find(option => String(option.value) === event.currentTarget.value)!.value)}>
      {options.map(option => <option key={String(option.value)} value={String(option.value)}>{option.label}</option>)}
    </select>
  </Field>;
}

const collapsedKey = (id: string) => `bitmapfontcraft.panel.${id}`;
const readCollapsed = (id: string) => {
  try { return localStorage.getItem(collapsedKey(id)) === '1'; } catch { return false; }
};

/** A docked panel with a header that collapses it; the state is remembered per panel. */
export function Panel({ id, title, actions, children, grow }: {
  id: string; title: string; actions?: ReactNode; children: ReactNode; grow?: boolean;
}) {
  const [collapsed, setCollapsed] = useState(() => readCollapsed(id));
  const toggle = () => {
    setCollapsed(!collapsed);
    try { localStorage.setItem(collapsedKey(id), collapsed ? '0' : '1'); } catch { /* storage may be unavailable */ }
  };
  return <section className={`panel${collapsed ? ' collapsed' : ''}${grow ? ' grow' : ''}`}>
    <header className="panel-head">
      <button type="button" className="panel-title" onClick={toggle}>
        {collapsed ? <ChevronRight size={12} /> : <ChevronDown size={12} />}{title}
      </button>
      {actions && <span className="panel-actions">{actions}</span>}
    </header>
    {!collapsed && <div className="panel-body">{children}</div>}
  </section>;
}

/** A layer-style row: a checkbox that switches an effect on, and its settings below while it is on. */
export function StyleRow({ label, enabled, onToggle, children }: {
  label: string; enabled: boolean; onToggle(enabled: boolean): void; children?: ReactNode;
}) {
  return <div className={enabled ? 'style-row on' : 'style-row'}>
    <label className="style-toggle">
      <input type="checkbox" checked={enabled} onChange={event => onToggle(event.currentTarget.checked)} />
      <span>{label}</span>
    </label>
    {enabled && children && <div className="style-body">{children}</div>}
  </div>;
}
