import { useMemo } from 'react';
import { fontInfo } from '../fonts/info';
import type { LoadedFont } from '../fonts/load';
import { useT, type MessageKey } from '../i18n';
import { Section } from '../ui/fields';

const embeddingKeys = {
  installable: 'embeddingInstallable',
  editable: 'embeddingEditable',
  preview: 'embeddingPreview',
  restricted: 'embeddingRestricted',
  unknown: 'embeddingUnknown',
} as const satisfies Record<string, MessageKey>;

export function FontInfo({ font }: { font: LoadedFont }) {
  const t = useT();
  const info = useMemo(() => fontInfo(font.font), [font]);
  const rows: [MessageKey, string | number][] = [
    ['infoFamily', info.family],
    ['infoStyle', info.style],
    ['infoPostscript', info.postscriptName],
    ['infoVersion', info.version],
    ['infoDesigner', info.designer],
    ['infoManufacturer', info.manufacturer],
    ['infoFormat', `${info.format} · ${font.fileName}`],
  ];
  const metrics: [MessageKey, number][] = [
    ['infoUnitsPerEm', info.unitsPerEm],
    ['metricAscender', info.ascent],
    ['metricDescender', info.descent],
    ['infoLineGap', info.lineGap],
    ['metricCapHeight', info.capHeight],
    ['metricXHeight', info.xHeight],
    ['infoGlyphs', info.glyphs],
    ['infoCharacters', info.characters],
  ];
  const restricted = info.embedding === 'restricted' || info.embedding === 'preview';
  return <>
    <Section title={t('sectionFont')}>
      <dl className="facts">
        {rows.filter(([, value]) => value !== '').map(([key, value]) => <Fact key={key} label={t(key)} value={value} />)}
      </dl>
    </Section>
    <Section title={t('sectionLicense')}>
      <p className={restricted ? 'badge warn' : 'badge'}>{t(embeddingKeys[info.embedding])}</p>
      {info.license && <p className="small">{info.license}</p>}
      {info.licenseURL && <p className="small muted">{info.licenseURL}</p>}
      {info.copyright && <p className="small muted">{info.copyright}</p>}
    </Section>
    <Section title={t('sectionMetrics')}>
      <dl className="facts">{metrics.map(([key, value]) => <Fact key={key} label={t(key)} value={value} />)}</dl>
    </Section>
    {info.features.length > 0 && <Section title={t('sectionFeatures')}>
      <p className="tags">{info.features.map(feature => <code key={feature}>{feature}</code>)}</p>
    </Section>}
    {info.axes.length > 0 && <Section title={t('sectionAxes')}>
      <p className="tags">{info.axes.map(axis => <code key={axis}>{axis}</code>)}</p>
    </Section>}
  </>;
}

function Fact({ label, value }: { label: string; value: string | number }) {
  return <><dt>{label}</dt><dd>{value}</dd></>;
}
