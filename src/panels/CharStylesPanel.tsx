import { ChevronDown, ChevronRight, Plus, Trash2, Type } from 'lucide-react';
import { Fragment } from 'react';
import { newOverride, type Layer, type Override } from '../bitmap/settings';
import { displayName, type LoadedFont } from '../fonts/load';
import { useT, type Translate } from '../i18n';
import { Field, NumberField, Panel, StyleRow } from '../ui/fields';

const PREVIEW = 14;

export function styleLabel(style: Override, t: Translate) {
  if (style.name) return style.name;
  const chars = [...style.chars];
  if (!chars.length) return t('charStyleEmpty');
  return chars.length > PREVIEW ? `${chars.slice(0, PREVIEW).join('')}…` : chars.join('');
}

/**
 * Character styles, like character styles in a layout app: picked characters drawn with another
 * typeface, their own layers, or a different size, offset and advance. The picked style is the
 * target of the Fonts and Layers panels; its settings open right under its row.
 */
export function CharStylesPanel({ styles, active, fonts, mainFont, mainLayers, onActivate, onChange }: {
  styles: Override[]; active: string | null; fonts: ReadonlyMap<string, LoadedFont>; mainFont: LoadedFont | null;
  mainLayers: Layer[]; onActivate(id: string | null): void; onChange(styles: Override[], label: string, activate?: string | null): void;
}) {
  const t = useT();
  const fontName = (key: string | null) => {
    if (!key) return mainFont ? displayName(mainFont) : t('charStyleMainFont');
    const font = fonts.get(key);
    return font ? displayName(font) : t('charStyleFontMissing');
  };
  const update = (style: Override, patch: Partial<Override>, what: string) =>
    onChange(styles.map(item => (item.id === style.id ? { ...item, ...patch } : item)), `${styleLabel(style, t)} · ${what}`);
  const current = styles.find(style => style.id === active);

  return <Panel id="char-styles" title={t('panelCharStyles')} actions={<>
    <button type="button" title={t('charStyleAdd')} disabled={styles.length >= 32}
      onClick={() => { const style = newOverride(); onChange([...styles, style], t('historyCharStyleAdded'), style.id); }}><Plus size={13} /></button>
    <button type="button" title={t('charStyleDelete')} disabled={!current}
      onClick={() => current && onChange(styles.filter(style => style !== current), t('historyCharStyleDeleted'), null)}><Trash2 size={13} /></button>
  </>}>
    <div className="panel-body flush">
      <ul className="layers">
        <li className={active === null ? 'layer selected' : 'layer'} onClick={() => onActivate(null)}>
          <span className="fold" />
          <span className="layer-thumb plain"><Type size={14} /></span>
          <span className="layer-name">{t('charStyleMain')}</span>
          <span className="layer-badges">{fontName(null)}</span>
        </li>
        {styles.map(style => {
          const picked = style.id === active;
          const badges = [style.font ? fontName(style.font) : '', style.layers ? t('charStyleOwnLayers') : '',
            style.scale !== 1 ? `${Math.round(style.scale * 100)}%` : ''].filter(Boolean).join(' · ');
          return <Fragment key={style.id}>
            <li className={picked ? 'layer selected' : 'layer'} onClick={() => onActivate(picked ? null : style.id)}>
              <span className="fold">{picked ? <ChevronDown size={12} /> : <ChevronRight size={12} />}</span>
              <span className="layer-thumb plain mono">{[...style.chars][0] ?? '·'}</span>
              <span className="layer-name mono">{styleLabel(style, t)}</span>
              {badges && <span className="layer-badges">{badges}</span>}
            </li>
            {picked && <li className="layer-editor">
              <Field label={t('charStyleChars')}>
                <input value={style.chars} placeholder="₺€$ 0123456789" onChange={event => update(style, { chars: event.currentTarget.value }, t('charStyleChars'))} />
              </Field>
              <Field label={t('charStyleName')}>
                <input value={style.name ?? ''} placeholder={styleLabel({ ...style, name: undefined }, t)}
                  onChange={event => update(style, { name: event.currentTarget.value || undefined }, t('charStyleName'))} />
              </Field>
              <div className="field">
                <span className="field-label">{t('charStyleFont')}</span>
                <span className="swatch">
                  <span className="selected-font">{fontName(style.font)}</span>
                  {style.font && <button type="button" className="quiet" onClick={() => update(style, { font: null }, t('charStyleFont'))}>
                    {t('charStyleUseMain')}</button>}
                </span>
              </div>
              <p className="small muted">{t('charStyleFontHint')}</p>
              <StyleRow label={t('charStyleOwnLayers')} enabled={style.layers !== null}
                onToggle={on => update(style, { layers: on ? structuredClone(mainLayers) : null }, t('charStyleOwnLayers'))}>
                <p className="small muted">{t('charStyleLayersHint')}</p>
              </StyleRow>
              <NumberField label={t('fieldSize')} value={Math.round(style.scale * 100)} min={10} max={1000} unit="%"
                onChange={value => update(style, { scale: value / 100 }, t('fieldSize'))} />
              <NumberField label={t('charStyleShiftX')} value={style.offset.x} min={-500} max={500} unit="px"
                onChange={x => update(style, { offset: { ...style.offset, x } }, t('sectionOffset'))} />
              <NumberField label={t('charStyleShiftY')} value={style.offset.y} min={-500} max={500} unit="px"
                onChange={y => update(style, { offset: { ...style.offset, y } }, t('sectionOffset'))} />
              <NumberField label={t('charStyleAdvance')} value={style.advance} min={-500} max={500} unit="px"
                onChange={advance => update(style, { advance }, t('charStyleAdvance'))} />
              <p className="small muted">{t('charStylePickHint')}</p>
            </li>}
          </Fragment>;
        })}
      </ul>
      {!styles.length && <p className="hint">{t('charStylesEmpty')}</p>}
    </div>
  </Panel>;
}
