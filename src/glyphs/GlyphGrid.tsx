import { useMemo, useState } from 'react';
import { hex } from '../bitmap/charset';
import { cssFamily, type LoadedFont } from '../fonts/load';
import { useT } from '../i18n';
import { Section } from '../ui/fields';

const pageSize = 600;

function matches(font: LoadedFont, query: string) {
  const all = [...font.font.characterSet].sort((a, b) => a - b);
  const trimmed = query.trim();
  if (!trimmed) return all;
  if ([...trimmed].length === 1) return all.filter(codePoint => codePoint === trimmed.codePointAt(0));
  const code = trimmed.match(/^(?:u\+|0x)?([0-9a-f]{2,6})$/i);
  const lower = trimmed.toLowerCase();
  return all.filter(codePoint =>
    (code && codePoint === parseInt(code[1], 16)) ||
    font.font.glyphForCodePoint(codePoint).name?.toLowerCase().includes(lower));
}

export function GlyphGrid({ font, selected, onSelect }: {
  font: LoadedFont; selected: number | null; onSelect(codePoint: number): void;
}) {
  const t = useT();
  const [query, setQuery] = useState('');
  const [limit, setLimit] = useState(pageSize);
  const codePoints = useMemo(() => matches(font, query), [font, query]);
  return <div className="glyphs">
    <div className="toolbar">
      <input className="grow" value={query} placeholder={t('glyphSearch')}
        onChange={event => { setQuery(event.currentTarget.value); setLimit(pageSize); }} />
      <span className="muted">{t('glyphCount', { count: codePoints.length })}</span>
    </div>
    <div className="scroll">
      <div className="glyph-grid" style={{ fontFamily: cssFamily(font) }}>
        {codePoints.slice(0, limit).map(codePoint => <button key={codePoint} type="button"
          className={codePoint === selected ? 'glyph selected' : 'glyph'} onClick={() => onSelect(codePoint)}>
          <span>{String.fromCodePoint(codePoint)}</span>
          <small>{hex(codePoint)}</small>
        </button>)}
      </div>
      {codePoints.length > limit &&
        <button type="button" className="more" onClick={() => setLimit(limit + pageSize)}>{t('glyphMore')}</button>}
    </div>
  </div>;
}

export function GlyphDetail({ font, codePoint, onAddToBitmap }: {
  font: LoadedFont; codePoint: number | null; onAddToBitmap(char: string): void;
}) {
  const t = useT();
  if (codePoint === null) return <Section title={t('sectionGlyph')}><p className="muted">{t('glyphPick')}</p></Section>;
  const glyph = font.font.glyphForCodePoint(codePoint);
  const char = String.fromCodePoint(codePoint);
  return <Section title={t('sectionGlyph')}>
    <div className="glyph-large" style={{ fontFamily: cssFamily(font) }}>{char}</div>
    <dl className="facts">
      <dt>{t('glyphCode')}</dt><dd>{hex(codePoint)}</dd>
      <dt>{t('glyphName')}</dt><dd>{glyph.name || '—'}</dd>
      <dt>{t('glyphId')}</dt><dd>{glyph.id}</dd>
      <dt>{t('glyphAdvance')}</dt><dd>{glyph.advanceWidth}</dd>
    </dl>
    <button type="button" onClick={() => onAddToBitmap(char)}>{t('glyphAddToBitmap')}</button>
  </Section>;
}
