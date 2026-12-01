import { ChevronDown, ChevronRight, Copy, Eye, EyeOff, Plus, Trash2 } from 'lucide-react';
import { Fragment, useState } from 'react';
import { blendModes, newLayer, type Layer, type Paint } from '../bitmap/settings';
import { useT, type MessageKey, type Translate } from '../i18n';
import { ColorField, NumberField, Panel, PercentField, SelectField, StyleRow } from '../ui/fields';
import { ColorAlphaField, cssPaint, joinColor, PaintEditor, splitColor } from './PaintEditor';

/** A layer's name: its own, else what it looks like it is for (the face on top, a rim, a glow, a twin). */
export function layerName(layers: Layer[], index: number, t: Translate) {
  const layer = layers[index];
  if (layer.name) return layer.name;
  if (index === layers.length - 1) return t('layerFace');
  if (!layer.fill && layer.stroke) return t('layerRim');
  if (layer.shadow && layer.shadow.distance === 0 && layer.shadow.blur > 0) return t('layerGlow');
  if (layer.offset.x || layer.offset.y) return t('layerTwin');
  return t('layerNumbered', { n: index + 1 });
}

const textFill = (paint: Paint | null) =>
  !paint ? { color: 'transparent' }
    : typeof paint === 'string' ? { color: paint }
    : { backgroundImage: cssPaint(paint), WebkitBackgroundClip: 'text', backgroundClip: 'text', color: 'transparent' };

function Thumb({ layer }: { layer: Layer }) {
  const rim = layer.stroke && typeof layer.stroke.paint === 'string' ? splitColor(layer.stroke.paint).rgb : undefined;
  return <span className="layer-thumb" style={{ ...textFill(layer.fill), WebkitTextStroke: rim ? `1px ${rim}` : undefined }}>A</span>;
}

/**
 * The layer stack, top first, with visibility, rename, drag-to-reorder, add, duplicate and delete.
 * The picked layer's properties open right under its row; clicking the picked row folds them.
 */
export function LayersPanel({ layers, selected, target, onSelect, onChange }: {
  layers: Layer[]; selected: number; target: string | null; onSelect(index: number): void;
  onChange(layers: Layer[], label: string, select?: number): void;
}) {
  const t = useT();
  const [open, setOpen] = useState(true);
  const [dragging, setDragging] = useState<number | null>(null);
  const [over, setOver] = useState<number | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  const order = layers.map((_, index) => index).reverse();
  const update = (index: number, patch: Partial<Layer>, label: string) =>
    onChange(layers.map((layer, i) => (i === index ? { ...layer, ...patch } : layer)), label);

  return <Panel id="layers" title={target ? `${t('panelLayers')} · ${target}` : t('panelLayers')} actions={<>
    <button type="button" title={t('layerAdd')} disabled={layers.length >= 24}
      onClick={() => {
        const next = [...layers];
        next.splice(selected + 1, 0, newLayer());
        onChange(next, t('historyLayerAdded'), selected + 1);
      }}><Plus size={13} /></button>
    <button type="button" title={t('layerDuplicate')} disabled={layers.length >= 24}
      onClick={() => {
        const next = [...layers];
        next.splice(selected + 1, 0, structuredClone(layers[selected]));
        onChange(next, t('historyLayerDuplicated'), selected + 1);
      }}><Copy size={13} /></button>
    <button type="button" title={t('layerDelete')} disabled={layers.length <= 1}
      onClick={() => onChange(layers.filter((_, i) => i !== selected), t('historyLayerDeleted'), Math.max(0, selected - 1))}>
      <Trash2 size={13} /></button>
  </>}>
    <div className="panel-body flush">
      <ul className="layers">
        {order.map(index => {
          const layer = layers[index];
          const badges = [layer.opacity < 1 ? `${Math.round(layer.opacity * 100)}%` : '', layer.blend !== 'normal' ? t(`blend.${layer.blend}` as MessageKey) : '']
            .filter(Boolean).join(' · ');
          const picked = index === selected;
          return <Fragment key={index}><li draggable
            className={['layer', picked ? 'selected' : '', layer.visible ? '' : 'hidden-layer', over === index ? 'dragover' : ''].join(' ')}
            onClick={() => {
              if (picked) setOpen(!open);
              else { onSelect(index); setOpen(true); }
            }}
            onDragStart={event => {
              setDragging(index);
              event.dataTransfer.effectAllowed = 'move';
              // WebKit starts a drag only when it carries data.
              event.dataTransfer.setData('text/plain', String(index));
            }}
            onDragOver={event => { if (dragging !== null) { event.preventDefault(); setOver(index); } }}
            onDragLeave={() => setOver(null)}
            onDragEnd={() => { setDragging(null); setOver(null); }}
            onDrop={event => {
              event.preventDefault();
              event.stopPropagation();
              if (dragging === null || dragging === index) return;
              const next = [...layers];
              const [moved] = next.splice(dragging, 1);
              next.splice(index, 0, moved);
              onChange(next, t('historyLayersReordered'), index);
              setDragging(null);
              setOver(null);
            }}>
            <span className="fold">{picked && (open ? <ChevronDown size={12} /> : <ChevronRight size={12} />)}</span>
            <button type="button" className="eye" title={t('layerVisibility')}
              onClick={event => { event.stopPropagation(); update(index, { visible: !layer.visible }, t('historyVisibility')); }}>
              {layer.visible ? <Eye size={14} /> : <EyeOff size={14} />}
            </button>
            <Thumb layer={layer} />
            {renaming === index
              ? <input autoFocus className="layer-name" defaultValue={layerName(layers, index, t)}
                onClick={event => event.stopPropagation()}
                onBlur={event => { update(index, { name: event.currentTarget.value.trim() || undefined }, t('historyRenamed')); setRenaming(null); }}
                onKeyDown={event => {
                  if (event.key === 'Enter') event.currentTarget.blur();
                  if (event.key === 'Escape') setRenaming(null);
                }} />
              : <span className="layer-name" onDoubleClick={() => setRenaming(index)}>{layerName(layers, index, t)}</span>}
            {badges && <span className="layer-badges">{badges}</span>}
          </li>
          {picked && open && <li className="layer-editor">
            <LayerEditor layers={layers} index={index}
              onChange={(next, label) => onChange(layers.map((item, i) => (i === index ? next : item)), label)} />
          </li>}
          </Fragment>;
        })}
      </ul>
    </div>
  </Panel>;
}

/** Everything about one layer: opacity, blend, tint, fill, stroke, offset and its shadow. */
function LayerEditor({ layers, index, onChange }: {
  layers: Layer[]; index: number; onChange(layer: Layer, label: string): void;
}) {
  const t = useT();
  const layer = layers[index];
  const name = layerName(layers, index, t);
  const set = (patch: Partial<Layer>, what: string) => onChange({ ...layer, ...patch }, `${name} · ${what}`);
  return <>
      <PercentField label={t('fieldOpacity')} value={layer.opacity} onChange={opacity => set({ opacity }, t('fieldOpacity'))} />
      <SelectField label={t('fieldBlend')} value={layer.blend}
        options={blendModes.map(value => ({ value, label: t(`blend.${value}` as MessageKey) }))}
        onChange={blend => set({ blend }, t('fieldBlend'))} />
      <StyleRow label={t('fieldTint')} enabled={layer.tint !== null} onToggle={on => set({ tint: on ? '#ffffff' : null }, t('fieldTint'))}>
        {layer.tint && <ColorField label={t('paintColor')} value={layer.tint} onChange={tint => set({ tint }, t('fieldTint'))} />}
      </StyleRow>

      <div className="subhead">{t('sectionFill')}</div>
      <PaintEditor paint={layer.fill} allowNone onChange={fill => set({ fill }, t('sectionFill'))} />

      <StyleRow label={t('sectionStroke')} enabled={layer.stroke !== null}
        onToggle={on => set({ stroke: on ? { width: 4, paint: '#000000', align: 'outside' } : null }, t('sectionStroke'))}>
        {layer.stroke && <>
          <NumberField label={t('fieldStrokeWidth')} value={layer.stroke.width} min={0} max={200} step={0.5} unit="px"
            onChange={width => set({ stroke: { ...layer.stroke!, width } }, t('sectionStroke'))} />
          <div className="field">
            <span className="field-label">{t('fieldStrokeAlign')}</span>
            <span className="segmented">
              {(['outside', 'center', 'inside'] as const).map(align => <button key={align} type="button"
                className={layer.stroke!.align === align ? 'on' : ''}
                onClick={() => set({ stroke: { ...layer.stroke!, align } }, t('sectionStroke'))}>{t(`align.${align}` as MessageKey)}</button>)}
            </span>
          </div>
          <PaintEditor paint={layer.stroke.paint} allowNone={false}
            onChange={paint => paint && set({ stroke: { ...layer.stroke!, paint } }, t('sectionStroke'))} />
        </>}
      </StyleRow>

      <div className="subhead">{t('sectionOffset')}</div>
      <NumberField label="X" value={layer.offset.x} min={-500} max={500} unit="px" onChange={x => set({ offset: { ...layer.offset, x } }, t('sectionOffset'))} />
      <NumberField label="Y" value={layer.offset.y} min={-500} max={500} unit="px" onChange={y => set({ offset: { ...layer.offset, y } }, t('sectionOffset'))} />

      <StyleRow label={t('sectionLayerShadow')} enabled={layer.shadow !== null}
        onToggle={on => set({ shadow: on ? { color: '#000000', alpha: 0.8, angle: 90, distance: 6, blur: 4 } : null }, t('sectionLayerShadow'))}>
        {layer.shadow && <>
          <ColorAlphaField label={t('paintColor')} value={joinColor(layer.shadow.color, layer.shadow.alpha)}
            onChange={color => set({ shadow: { ...layer.shadow!, color: color.slice(0, 7), alpha: splitColor(color).alpha } }, t('sectionLayerShadow'))} />
          <NumberField label={t('fieldAngle')} value={layer.shadow.angle} min={-180} max={180} unit="°"
            onChange={angle => set({ shadow: { ...layer.shadow!, angle } }, t('sectionLayerShadow'))} />
          <NumberField label={t('fieldDistance')} value={layer.shadow.distance} min={0} max={500} unit="px"
            onChange={distance => set({ shadow: { ...layer.shadow!, distance } }, t('sectionLayerShadow'))} />
          <NumberField label={t('fieldBlur')} value={layer.shadow.blur} min={0} max={500} unit="px"
            onChange={blur => set({ shadow: { ...layer.shadow!, blur } }, t('sectionLayerShadow'))} />
        </>}
      </StyleRow>
  </>;
}
