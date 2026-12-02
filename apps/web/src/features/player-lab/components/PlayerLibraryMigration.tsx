import { useTranslation } from 'react-i18next';
import { Button, Icon } from '@managerhub/ui';
import type { usePlayerLibrary } from '../../../usePlayerLibrary';
import './player-library-migration.css';

type Props = { library: ReturnType<typeof usePlayerLibrary> };

/** Same compact confirmation and resumable progress in every library consumer. */
export default function PlayerLibraryMigration({library}:Props) {
  const {t}=useTranslation();
  const preview=library.legacy ?? library.migrationPending;
  if (!library.desktop || !preview.length) return null;
  const resuming=library.legacy===null;
  const busy=library.activity!==null || library.loading;
  return <section className="player-library-migration" aria-label={t('Previous browser player exports')}>
    <div className="player-library-migration__title"><Icon name="database" size={17}/><strong>{t(resuming?'Resume player library copy':'Previous browser player exports')}</strong></div>
    <p>{t(resuming?'Copied lists stay on this device. Continue the remaining copy, or leave the remaining lists in the browser.':'Copy your saved player lists onto this device, or start with an empty device library. Previous browser records remain unchanged.')}</p>
    <details>
      <summary>{preview.length} {t('player lists to copy')}</summary>
      <ul>{preview.map(item=><li key={item.id}><span title={item.fileName}>{item.fileName}</span><small>{item.playerCount.toLocaleString()} {t('players')}</small></li>)}</ul>
    </details>
    {resuming && <p role="status">{library.items.length} {t('lists copied')} · {preview.length} {t('remaining')}</p>}
    <div className="player-library-migration__actions">
      <Button variant="primary" disabled={busy || !!library.error} onClick={()=>void library.migrate(true)}>{t(resuming?'Resume copy':'Copy previous player lists')}</Button>
      <Button disabled={busy || !!library.error} onClick={()=>void library.migrate(false)}>{t(resuming?'Leave remaining in browser':'Start empty on this device')}</Button>
    </div>
  </section>;
}
