import { embedding } from '../fonts/embedding';
import { displayName, type LoadedFont } from '../fonts/load';
import { useT } from '../i18n';
import { CheckField, ColorField, Field, NumberField, Section, SelectField } from '../ui/fields';
import type { GenerateState } from './BitmapView';
import { hex, parseRanges, presetIds, type PresetId } from './charset';
import { kerningLimit } from './kerning';
import type { BitmapSettings } from './settings';

const presetKeys = {
  ascii: 'presetAscii',
  digits: 'presetDigits',
  'digits-symbols': 'presetDigitsSymbols',
  'latin-1': 'presetLatin1',
  'latin-ext-a': 'presetLatinExtA',
  turkish: 'presetTurkish',
  cyrillic: 'presetCyrillic',
  greek: 'presetGreek',
} as const;

export function BitmapInspector({ font, settings, onChange, state, onExport }: {
  font: LoadedFont; settings: BitmapSettings; onChange(settings: BitmapSettings): void; state: GenerateState; onExport(): void;
}) {
  const t = useT();
  const set = <K extends keyof BitmapSettings>(key: K, value: Partial<BitmapSettings[K]> | BitmapSettings[K]) =>
    onChange({ ...settings, [key]: typeof value === 'object' ? { ...(settings[key] as object), ...value } : value });
  const togglePreset = (id: PresetId, on: boolean) =>
    set('charset', { presets: on ? [...settings.charset.presets, id] : settings.charset.presets.filter(value => value !== id) });
  const { result } = state;
  const rangesValid = parseRanges(settings.charset.ranges) !== null;
  const license = embedding(font.font);

  return <>
    <Section title={t('sectionExport')}>
      <p className="selected-font"><strong>{displayName(font)}</strong> <span className="muted">{font.fileName}</span></p>
      {(license === 'restricted' || license === 'preview') && <p className="small warn-text">
        {t(license === 'restricted' ? 'licenseRestricted' : 'licensePreview')}
      </p>}
      <Field label={t('fieldName')}>
        <input value={settings.name}
          onChange={event => set('name', event.currentTarget.value.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '') || 'font')} />
      </Field>
      <button type="button" className="primary" disabled={!result} onClick={onExport}>{t('exportZip')}</button>
      {result && <p className="small muted">
        {t('statsGlyphs', { count: result.data.chars.length })} · {t('statsPages', { count: result.pages.length })} ·
        {' '}{t('statsFill', { percent: Math.round(result.fill * 100) })} · {t('statsKerning', { count: result.data.kernings.length })}
      </p>}
      {result && result.missing.length > 0 && <p className="small warn-text">
        {t('missingChars', { count: result.missing.length })}{' '}
        <span className="mono">{result.missing.slice(0, 24).map(hex).join(' ')}{result.missing.length > 24 ? ' …' : ''}</span>
      </p>}
      {result?.kerningSkipped && <p className="small warn-text">{t('kerningSkipped', { limit: kerningLimit })}</p>}
    </Section>

    <Section title={t('sectionCharset')}>
      <div className="checks">
        {presetIds.map(id => <CheckField key={id} label={t(presetKeys[id])}
          checked={settings.charset.presets.includes(id)} onChange={on => togglePreset(id, on)} />)}
      </div>
      <Field label={t('fieldRanges')}>
        <input className={rangesValid ? '' : 'invalid'} value={settings.charset.ranges} placeholder="U+0020-007E, U+20AC"
          onChange={event => set('charset', { ranges: event.currentTarget.value })} />
      </Field>
      <Field label={t('fieldExtra')}>
        <textarea rows={2} value={settings.charset.extra} onChange={event => set('charset', { extra: event.currentTarget.value })} />
      </Field>
    </Section>

    <Section title={t('sectionSize')}>
      <NumberField label={t('fieldSize')} value={settings.size} min={4} max={512} onChange={value => set('size', value)} />
      <NumberField label={t('fieldLineSpacing')} value={settings.lineSpacing} min={0.5} max={3} step={0.05}
        onChange={value => set('lineSpacing', value)} />
      <SelectField label={t('fieldSupersample')} value={settings.supersample}
        options={[1, 2, 4].map(value => ({ value: value as 1 | 2 | 4, label: `${value}×` }))}
        onChange={value => set('supersample', value)} />
    </Section>

    <Section title={t('sectionFill')}>
      <SelectField label={t('fieldFillType')} value={settings.fill.type}
        options={[{ value: 'solid' as const, label: t('fillSolid') }, { value: 'gradient' as const, label: t('fillGradient') }]}
        onChange={type => set('fill', { type })} />
      {settings.fill.type === 'solid'
        ? <ColorField label={t('fieldFill')} value={settings.fill.color} onChange={color => set('fill', { color })} />
        : <>
          <ColorField label={t('fieldGradientTop')} value={settings.fill.top} onChange={top => set('fill', { top })} />
          <ColorField label={t('fieldGradientBottom')} value={settings.fill.bottom} onChange={bottom => set('fill', { bottom })} />
        </>}
      <NumberField label={t('fieldStroke')} value={settings.stroke.width} min={0} max={64} step={0.5}
        onChange={width => set('stroke', { width })} />
      {settings.stroke.width > 0 && <>
        <ColorField label={t('fieldStrokeColor')} value={settings.stroke.color} onChange={color => set('stroke', { color })} />
        <SelectField label={t('fieldStrokeJoin')} value={settings.stroke.join}
          options={(['round', 'miter', 'bevel'] as const).map(value => ({ value, label: value }))}
          onChange={join => set('stroke', { join })} />
      </>}
      <CheckField label={t('fieldKerning')} checked={settings.kerning} onChange={kerning => set('kerning', kerning)} />
    </Section>

    <Section title={t('sectionEffects')}>
      <CheckField label={t('fieldBevel')} checked={settings.bevel.enabled} onChange={enabled => set('bevel', { enabled })} />
      {settings.bevel.enabled && <>
        <NumberField label={t('fieldBevelThickness')} value={settings.bevel.thickness} min={1} max={16} step={0.5}
          onChange={thickness => set('bevel', { thickness })} />
        <NumberField label={t('fieldBevelAngle')} value={settings.bevel.angle} min={0} max={360} step={5}
          onChange={angle => set('bevel', { angle })} />
        <ColorField label={t('fieldBevelLight')} value={settings.bevel.lightColor} onChange={lightColor => set('bevel', { lightColor })} />
        <NumberField label={t('fieldBevelLightAlpha')} value={settings.bevel.lightAlpha} min={0} max={1} step={0.05}
          onChange={lightAlpha => set('bevel', { lightAlpha })} />
        <ColorField label={t('fieldBevelShadow')} value={settings.bevel.shadowColor} onChange={shadowColor => set('bevel', { shadowColor })} />
        <NumberField label={t('fieldBevelShadowAlpha')} value={settings.bevel.shadowAlpha} min={0} max={1} step={0.05}
          onChange={shadowAlpha => set('bevel', { shadowAlpha })} />
      </>}
      <CheckField label={t('fieldGlow')} checked={settings.glow.enabled} onChange={enabled => set('glow', { enabled })} />
      {settings.glow.enabled && <>
        <NumberField label={t('fieldGlowDistance')} value={settings.glow.distance} min={1} max={32}
          onChange={distance => set('glow', { distance: Math.round(distance) })} />
        <NumberField label={t('fieldGlowStrength')} value={settings.glow.strength} min={0} max={10} step={0.25}
          onChange={strength => set('glow', { strength })} />
        <ColorField label={t('fieldGlowColor')} value={settings.glow.color} onChange={color => set('glow', { color })} />
        <NumberField label={t('fieldGlowAlpha')} value={settings.glow.alpha} min={0} max={1} step={0.05}
          onChange={alpha => set('glow', { alpha })} />
      </>}
      <CheckField label={t('fieldShadow')} checked={settings.shadow.enabled} onChange={enabled => set('shadow', { enabled })} />
      {settings.shadow.enabled && <>
        <NumberField label={t('fieldShadowX')} value={settings.shadow.x} min={-64} max={64} onChange={x => set('shadow', { x })} />
        <NumberField label={t('fieldShadowY')} value={settings.shadow.y} min={-64} max={64} onChange={y => set('shadow', { y })} />
        <NumberField label={t('fieldShadowBlur')} value={settings.shadow.blur} min={0} max={32} step={0.5}
          onChange={blur => set('shadow', { blur })} />
        <ColorField label={t('fieldShadowColor')} value={settings.shadow.color} onChange={color => set('shadow', { color })} />
        <NumberField label={t('fieldShadowAlpha')} value={settings.shadow.alpha} min={0} max={1} step={0.05}
          onChange={alpha => set('shadow', { alpha })} />
      </>}
    </Section>

    <Section title={t('sectionAtlas')}>
      <SelectField label={t('fieldMaxSize')} value={settings.atlas.maxSize}
        options={([256, 512, 1024, 2048, 4096] as const).map(value => ({ value, label: `${value}` }))}
        onChange={maxSize => set('atlas', { maxSize })} />
      <NumberField label={t('fieldPadding')} value={settings.atlas.padding} min={0} max={32} onChange={padding => set('atlas', { padding })} />
      <NumberField label={t('fieldSpacing')} value={settings.atlas.spacing} min={0} max={32} onChange={spacing => set('atlas', { spacing })} />
      <CheckField label={t('fieldPot')} checked={settings.atlas.pot} onChange={pot => set('atlas', { pot })} />
      <CheckField label={t('fieldMultiPage')} checked={settings.atlas.multiPage} onChange={multiPage => set('atlas', { multiPage })} />
    </Section>
  </>;
}
