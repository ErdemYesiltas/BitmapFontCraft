import { Download, History } from 'lucide-react';
import { hex, parseRanges, presetIds, type PresetId } from '../bitmap/charset';
import type { Generated } from '../bitmap/generate';
import { kerningLimit } from '../bitmap/kerning';
import type { BitmapSettings, Effects, Recipe } from '../bitmap/settings';
import { embedding } from '../fonts/embedding';
import { displayName, type LoadedFont } from '../fonts/load';
import type { Step } from '../history';
import { useT, type MessageKey } from '../i18n';
import { CheckField, ColorField, Field, NumberField, Panel, PercentField, SelectField, StyleRow } from '../ui/fields';

type Change<T> = (value: T, label: string) => void;

export function CharacterPanel({ recipe, onChange }: { recipe: Recipe; onChange: Change<Recipe> }) {
  const t = useT();
  const font = recipe.font;
  const set = (patch: Partial<Recipe['font']>, label: string) => onChange({ ...recipe, font: { ...font, ...patch } }, label);
  return <Panel id="character" title={t('panelCharacter')}>
    <div className="panel-body">
      <NumberField label={t('fieldSize')} value={font.size} min={1} max={1000} unit="px" onChange={size => set({ size }, t('fieldSize'))} />
      <NumberField label={t('fieldScaleX')} value={Math.round(font.scaleX * 100)} min={10} max={1000} unit="%"
        onChange={value => set({ scaleX: value / 100 }, t('fieldScaleX'))} />
      <NumberField label={t('fieldScaleY')} value={Math.round(font.scaleY * 100)} min={10} max={1000} unit="%"
        onChange={value => set({ scaleY: value / 100 }, t('fieldScaleY'))} />
      <NumberField label={t('fieldLetterSpacing')} value={font.letterSpacing} min={-200} max={200} step={0.5} unit="px"
        onChange={letterSpacing => set({ letterSpacing }, t('fieldLetterSpacing'))} />
      <NumberField label={t('fieldLineSpacing')} value={font.lineSpacing} min={0.5} max={3} step={0.05} unit="×"
        onChange={lineSpacing => set({ lineSpacing }, t('fieldLineSpacing'))} />
      <div className="field">
        <span className="field-label">{t('fieldGradientBox')}</span>
        <span className="segmented">
          {(['line', 'glyph'] as const).map(box => <button key={box} type="button" className={recipe.gradientBox === box ? 'on' : ''}
            onClick={() => onChange({ ...recipe, gradientBox: box }, t('fieldGradientBox'))}>{t(box === 'line' ? 'boxLine' : 'boxGlyph')}</button>)}
        </span>
      </div>
    </div>
  </Panel>;
}

export function EffectsPanel({ effects, onChange }: { effects: Effects; onChange: Change<Effects> }) {
  const t = useT();
  const { bevel, glow, shadow } = effects;
  const set = <K extends keyof Effects>(key: K, patch: Partial<Effects[K]>, label: string) =>
    onChange({ ...effects, [key]: { ...effects[key], ...patch } }, label);
  return <Panel id="effects" title={t('panelEffects')}>
    <div className="panel-body">
      <StyleRow label={t('effectBevel')} enabled={bevel.enabled} onToggle={enabled => set('bevel', { enabled }, t('effectBevel'))}>
        <NumberField label={t('fieldBevelSize')} value={bevel.thickness} min={1} max={16} step={0.5} unit="px"
          onChange={thickness => set('bevel', { thickness }, t('effectBevel'))} />
        <NumberField label={t('fieldAngle')} value={bevel.angle} min={0} max={360} step={5} unit="°"
          onChange={angle => set('bevel', { angle }, t('effectBevel'))} />
        <ColorField label={t('fieldHighlight')} value={bevel.lightColor} onChange={lightColor => set('bevel', { lightColor }, t('effectBevel'))} />
        <PercentField label={t('fieldOpacity')} value={bevel.lightAlpha} onChange={lightAlpha => set('bevel', { lightAlpha }, t('effectBevel'))} />
        <ColorField label={t('fieldShade')} value={bevel.shadowColor} onChange={shadowColor => set('bevel', { shadowColor }, t('effectBevel'))} />
        <PercentField label={t('fieldOpacity')} value={bevel.shadowAlpha} onChange={shadowAlpha => set('bevel', { shadowAlpha }, t('effectBevel'))} />
      </StyleRow>
      <StyleRow label={t('effectGlow')} enabled={glow.enabled} onToggle={enabled => set('glow', { enabled }, t('effectGlow'))}>
        <NumberField label={t('fieldSpread')} value={glow.distance} min={1} max={32} unit="px"
          onChange={distance => set('glow', { distance: Math.round(distance) }, t('effectGlow'))} />
        <NumberField label={t('fieldStrength')} value={glow.strength} min={0} max={10} step={0.25}
          onChange={strength => set('glow', { strength }, t('effectGlow'))} />
        <ColorField label={t('paintColor')} value={glow.color} onChange={color => set('glow', { color }, t('effectGlow'))} />
        <PercentField label={t('fieldOpacity')} value={glow.alpha} onChange={alpha => set('glow', { alpha }, t('effectGlow'))} />
      </StyleRow>
      <StyleRow label={t('effectShadow')} enabled={shadow.enabled} onToggle={enabled => set('shadow', { enabled }, t('effectShadow'))}>
        <NumberField label="X" value={shadow.x} min={-64} max={64} unit="px" onChange={x => set('shadow', { x }, t('effectShadow'))} />
        <NumberField label="Y" value={shadow.y} min={-64} max={64} unit="px" onChange={y => set('shadow', { y }, t('effectShadow'))} />
        <NumberField label={t('fieldBlur')} value={shadow.blur} min={0} max={32} step={0.5} unit="px"
          onChange={blur => set('shadow', { blur }, t('effectShadow'))} />
        <ColorField label={t('paintColor')} value={shadow.color} onChange={color => set('shadow', { color }, t('effectShadow'))} />
        <PercentField label={t('fieldOpacity')} value={shadow.alpha} onChange={alpha => set('shadow', { alpha }, t('effectShadow'))} />
      </StyleRow>
      <p className="small muted">{t('effectsNote')}</p>
    </div>
  </Panel>;
}

const presetKeys: Record<PresetId, MessageKey> = {
  ascii: 'presetAscii', 'latin-1': 'presetLatin1', 'latin-ext-a': 'presetLatinExtA',
  turkish: 'presetTurkish', cyrillic: 'presetCyrillic', greek: 'presetGreek',
};

export function CharsetPanel({ charset, result, onChange }: {
  charset: BitmapSettings['charset']; result: Generated | null; onChange: Change<BitmapSettings['charset']>;
}) {
  const t = useT();
  const set = (patch: Partial<BitmapSettings['charset']>) => onChange({ ...charset, ...patch }, t('panelCharset'));
  const report = result?.currencies;
  return <Panel id="charset" title={t('panelCharset')}>
    <div className="panel-body">
      <div className="checks">
        {presetIds.map(id => <CheckField key={id} label={t(presetKeys[id])} checked={charset.presets.includes(id)}
          onChange={on => set({ presets: on ? [...charset.presets, id] : charset.presets.filter(value => value !== id) })} />)}
      </div>
      <div className="subhead">{t('charsetNumbers')}</div>
      <div className="checks">
        <CheckField label={t('charsetDigits')} checked={charset.digits} onChange={digits => set({ digits })} />
        <CheckField label={t('charsetSeparators')} checked={charset.separators} onChange={separators => set({ separators })} />
        <CheckField label={t('charsetIsoLetters')} checked={charset.isoLetters} onChange={isoLetters => set({ isoLetters })} />
      </div>
      <div className="field">
        <span className="field-label">{t('charsetCurrencies')}</span>
        <span className="segmented">
          {(['none', 'all', 'list'] as const).map(mode => <button key={mode} type="button" className={charset.currencies === mode ? 'on' : ''}
            onClick={() => set({ currencies: mode })}>{t(`currencies.${mode}` as MessageKey)}</button>)}
        </span>
      </div>
      {charset.currencies === 'list' && <Field label={t('charsetCurrencyList')}>
        <input value={charset.currencyList} placeholder="EUR, USD, TRY" onChange={event => set({ currencyList: event.currentTarget.value })} />
      </Field>}
      {(charset.separators || charset.currencies !== 'none') && <Field label={t('charsetLocales')}>
        <input value={charset.locales} title={charset.locales} onChange={event => set({ locales: event.currentTarget.value })} />
      </Field>}
      {report && <p className="small muted">
        {t('currencyReport', { symbol: report.symbol.length, partial: report.partial.length, iso: report.iso.length })}
        {report.iso.length > 0 && <span className="mono"> {report.iso.slice(0, 12).join(' ')}{report.iso.length > 12 ? ' …' : ''}</span>}
      </p>}
      <div className="subhead">{t('charsetMore')}</div>
      <Field label={t('fieldRanges')}>
        <input className={parseRanges(charset.ranges) === null ? 'invalid' : ''} value={charset.ranges} placeholder="U+0020-007E, U+20AC"
          onChange={event => set({ ranges: event.currentTarget.value })} />
      </Field>
      <Field label={t('fieldExtra')}>
        <textarea rows={2} value={charset.chars} onChange={event => set({ chars: event.currentTarget.value })} />
      </Field>
      {result && result.missing.length > 0 && <p className="small warn-text">
        {t('missingChars', { count: result.missing.length })}{' '}
        <span className="mono">{result.missing.slice(0, 16).map(hex).join(' ')}{result.missing.length > 16 ? ' …' : ''}</span>
      </p>}
    </div>
  </Panel>;
}

export function ExportPanel({ font, settings, result, onName, onBake, onExport }: {
  font: LoadedFont; settings: BitmapSettings; result: Generated | null;
  onName(name: string): void; onBake: Change<BitmapSettings['bake']>; onExport(): void;
}) {
  const t = useT();
  const { bake } = settings;
  const set = (patch: Partial<BitmapSettings['bake']>) => onBake({ ...bake, ...patch }, t('panelExport'));
  const license = embedding(font.font);
  return <Panel id="export" title={t('panelExport')} actions={
    <button type="button" title={t('exportZip')} disabled={!result} onClick={onExport}><Download size={13} /></button>}>
    <div className="panel-body">
      <p className="selected-font"><strong>{displayName(font)}</strong> <span className="muted small">{font.fileName}</span></p>
      {(license === 'restricted' || license === 'preview') && <p className="small warn-text">
        {t(license === 'restricted' ? 'licenseRestricted' : 'licensePreview')}</p>}
      <Field label={t('fieldName')}>
        <input value={settings.name} onChange={event => onName(event.currentTarget.value.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '') || 'font')} />
      </Field>
      <div className="field">
        <span className="field-label">{t('fieldFormat')}</span>
        <span className="segmented">
          <button type="button" className={bake.format === 'xml' ? 'on' : ''} onClick={() => set({ format: 'xml' })}>XML</button>
          <button type="button" className={bake.format === 'text' ? 'on' : ''} onClick={() => set({ format: 'text' })}>{t('formatText')}</button>
        </span>
      </div>
      <NumberField label={t('fieldBakeScale')} value={bake.scale} min={0.1} max={4} step={0.05} unit="×" onChange={scale => set({ scale })} />
      <SelectField label={t('fieldSupersample')} value={bake.supersample}
        options={[1, 2, 4].map(value => ({ value: value as 1 | 2 | 4, label: `${value}×` }))} onChange={supersample => set({ supersample })} />
      <NumberField label={t('fieldPadding')} value={bake.padding} min={0} max={32} unit="px" onChange={padding => set({ padding })} />
      <NumberField label={t('fieldExtrude')} value={bake.extrude} min={0} max={8} unit="px" onChange={extrude => set({ extrude })} />
      <SelectField label={t('fieldMaxSize')} value={bake.maxSize}
        options={([256, 512, 1024, 2048, 4096] as const).map(value => ({ value, label: `${value}` }))} onChange={maxSize => set({ maxSize })} />
      <div className="checks">
        <CheckField label={t('fieldKerning')} checked={bake.kerning} onChange={kerning => set({ kerning })} />
        <CheckField label={t('fieldPot')} checked={bake.pot} onChange={pot => set({ pot })} />
        <CheckField label={t('fieldMultiPage')} checked={bake.multiPage} onChange={multiPage => set({ multiPage })} />
      </div>
      {result?.kerningSkipped && <p className="small warn-text">{t('kerningSkipped', { limit: kerningLimit })}</p>}
      <button type="button" className="primary" disabled={!result} onClick={onExport}><Download size={14} />{t('exportZip')}</button>
    </div>
  </Panel>;
}

export function HistoryPanel<T>({ steps, index, onGo }: { steps: Step<T>[]; index: number; onGo(index: number): void }) {
  const t = useT();
  return <Panel id="history" title={t('panelHistory')}>
    <div className="panel-body flush">
      <ul className="history">
        {steps.map((step, at) => <li key={at} className={at === index ? 'current' : at > index ? 'future' : ''} onClick={() => onGo(at)}>
          <History size={12} /><span>{step.label}</span>
        </li>)}
      </ul>
    </div>
  </Panel>;
}
