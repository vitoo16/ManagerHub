import { useTranslation } from 'react-i18next';
import { Button, Icon } from '@managerhub/ui';
import type { HistoricalSnapshotMode } from '@managerhub/domain';
import type { useHistoricalSnapshotLibrary } from '../../useHistoricalSnapshotLibrary';

type Props = { library: ReturnType<typeof useHistoricalSnapshotLibrary>; mode: HistoricalSnapshotMode; busy: boolean };

/** Summary-only consent and durable per-mode progress. Browser originals are retained. */
export function HistoricalLibraryMigration({library,mode,busy}:Props) {
  const {t}=useTranslation();
  const preview=library.legacy??library.migrationPending;
  if (!library.desktop || !preview.length) return null;
  const resuming=library.legacy===null;
  const disabled=busy || library.loading || library.activity!==null || !!library.error;
  return <section className="historical-migration" aria-label={t('Previous historical snapshots')}>
    <div className="historical-migration-title"><Icon name="database" size={18}/>
      <strong>{t(resuming?'Resume historical snapshot copy':'Previous historical snapshots')} · {t(mode==='editor'?'Editor':'Realism')}</strong>
    </div>
    <p>{t(resuming?'Continue the remaining copy or leave remaining snapshots in the previous library.':'Copy the snapshots for this mode onto this device, or keep the device library without copying them.')}</p>
    {mode==='editor' && <p>{t('Copying Editor snapshots also retains their separate redacted Realism projections.')}</p>}
    <details>
      <summary>{preview.length} {t('snapshots to copy')}</summary>
      <ul>{preview.map(item=><li key={item.id}><span title={item.fileName}>{item.fileName}</span><small>{item.playerCount.toLocaleString()} {t('observed records')}</small></li>)}</ul>
    </details>
    <p role="status">{library.items.length} {t('snapshots on this device')} · {preview.length} {t('remaining to copy')}</p>
    <div className="historical-migration-actions">
      <Button variant="primary" disabled={disabled} onClick={()=>void library.migrate(true)}>{t(resuming?'Resume snapshot copy':'Copy previous snapshots')}</Button>
      <Button disabled={disabled} onClick={()=>void library.migrate(false)}>{t(resuming?'Leave remaining snapshots in browser':'Keep device library without copying')}</Button>
    </div>
    <small>{t('Previous browser snapshots are not changed or deleted.')}</small>
  </section>;
}
