import { useState, type ReactNode } from 'react';

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="field"><span>{label}</span>{children}</label>;
}

export function NumberField({ label, value, min, max, step = 1, onChange }: {
  label: string; value: number; min: number; max: number; step?: number; onChange(value: number): void;
}) {
  // Keep what is being typed; apply it live only while it is in range, and clamp when the field is left.
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    const next = Number(draft);
    if (draft !== null && draft.trim() !== '' && Number.isFinite(next)) onChange(Math.min(max, Math.max(min, next)));
    setDraft(null);
  };
  return <Field label={label}>
    <input type="number" value={draft ?? value} min={min} max={max} step={step}
      onChange={event => {
        const text = event.currentTarget.value;
        const next = Number(text);
        setDraft(text);
        if (text.trim() !== '' && Number.isFinite(next) && next >= min && next <= max) onChange(next);
      }}
      onBlur={commit}
      onKeyDown={event => { if (event.key === 'Enter') commit(); }} />
  </Field>;
}

export function ColorField({ label, value, onChange }: { label: string; value: string; onChange(value: string): void }) {
  return <Field label={label}>
    <input type="color" value={value} onChange={event => onChange(event.currentTarget.value)} />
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

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return <section className="section"><h3>{title}</h3>{children}</section>;
}
