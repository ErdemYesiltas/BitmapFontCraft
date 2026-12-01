import { FolderOpen, Search, X } from 'lucide-react';
import { displayName, previewFamily, type LoadedFont } from '../fonts/load';
import type { InstalledFont, InstalledSource } from '../fonts/system';
import { useT } from '../i18n';
import { Panel } from '../ui/fields';

/** Installed fonts are drawn in their own face by family name; a long list shows only the first matches. */
const SHOWN = 300;

export function FontsPanel({ added, installed, source, selectedKey, target, query, busy, onQuery, onPickAdded, onRemove, onPickInstalled, onListInstalled, onOpen, onClearTarget }: {
  added: LoadedFont[]; installed: InstalledFont[] | null; source: InstalledSource | null; selectedKey: string | null;
  /** The character style a pick goes to, or null for the main typeface. */
  target: string | null; onClearTarget(): void;
  query: string; busy: boolean; onQuery(query: string): void; onPickAdded(font: LoadedFont): void; onRemove(font: LoadedFont): void;
  onPickInstalled(font: InstalledFont): void; onListInstalled(): void; onOpen(): void;
}) {
  const t = useT();
  const needle = query.trim().toLowerCase();
  const matches = (text: string) => !needle || text.toLowerCase().includes(needle);
  const addedVisible = added.filter(item => matches(`${displayName(item)} ${item.fileName}`));
  const installedVisible = installed?.filter(item => matches(`${item.family} ${item.style} ${item.postscriptName}`)) ?? [];
  return <Panel id="fonts" title={t('panelFonts')} actions={
    <button type="button" title={t('open')} disabled={busy} onClick={onOpen}><FolderOpen size={13} /></button>}>
    <div className="panel-body flush">
      {target && <div className="target-bar">
        <span>{t('fontTarget', { style: target })}</span>
        <button type="button" className="quiet" onClick={onClearTarget}>{t('charStyleMain')}</button>
      </div>}
      <label className="search"><Search size={13} />
        <input value={query} placeholder={t('searchFonts')} onChange={event => onQuery(event.currentTarget.value)} />
      </label>
      <div className="font-list">
        <div className="font-group"><span>{t('addedFonts')}</span><span>{added.length || ''}</span></div>
        {added.length === 0 && <p className="hint">{t('dropHint')}</p>}
        <ul>
          {addedVisible.map(item => <li key={item.id} className={selectedKey === `added:${item.id}` ? 'selected' : ''}>
            <button type="button" className="font-name" onClick={() => onPickAdded(item)}>
              <span style={{ fontFamily: previewFamily(item) }}>{displayName(item)}</span>
              <small>{item.fileName}</small>
            </button>
            <button type="button" className="icon" title={t('remove')} onClick={() => onRemove(item)}><X size={12} /></button>
          </li>)}
        </ul>
        <div className="font-group"><span>{t('installedFonts')}</span><span>{installed?.length || ''}</span></div>
        {!source && <p className="hint">{t('installedUnavailable')}</p>}
        {source && !installed && <button type="button" className="wide" disabled={busy} onClick={onListInstalled}>{t('installedShow')}</button>}
        {installed?.length === 0 && <p className="hint">{t('installedEmpty')}</p>}
        <ul>
          {installedVisible.slice(0, SHOWN).map(item => <li key={item.key} className={selectedKey === item.key ? 'selected' : ''}>
            <button type="button" className="font-name" disabled={busy} onClick={() => onPickInstalled(item)}>
              <span style={{ fontFamily: `"${item.family}", system-ui` }}>{item.family}</span>
              <small>{item.style}</small>
            </button>
          </li>)}
        </ul>
        {installedVisible.length > SHOWN && <p className="hint">{t('installedMore', { count: installedVisible.length - SHOWN })}</p>}
      </div>
    </div>
  </Panel>;
}
