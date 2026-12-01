import { memo, useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Icon, Surface } from '@managerhub/ui';
import PlayerLibraryMigration from '../../player-lab/components/PlayerLibraryMigration';
import { usePlayerLibrary, type OpenPlayerDataset } from '../../../usePlayerLibrary';

interface Props { readonly onDataset: OpenPlayerDataset }

/** Reuse the same explicitly saved exports as Player Lab. */
function SavedSquadRosterPicker({ onDataset }: Props) {
  const { t } = useTranslation();
  const library = usePlayerLibrary();
  const [selectedId, setSelectedId] = useState('');
  const [opening, setOpening] = useState(false);
  const openSaved = useCallback(async () => {
    if (!selectedId || opening) return;
    setOpening(true);
    try {
      await onDataset(() => library.open(selectedId));
    } finally { setOpening(false); }
  }, [selectedId, opening, library.open, onDataset]);

  if (library.loading) return <p className="squad-roster-picker__loading" role="status">{t('Checking saved player exports…')}</p>;
  if (!library.items.length && !library.error && (!library.desktop || library.ready)) return null;
  return <Surface className="squad-roster-picker">
    <div>
      <strong><Icon name="database" size={16}/>{t('Open a saved player list')}</strong>
      <p>{t('Pick a list you previously saved in Player Lab. Then restore its Plan A/B if available.')}</p>
    </div>
    <PlayerLibraryMigration library={library}/>
    {library.items.length > 0 && (!library.desktop || library.ready) && <div className="squad-roster-picker__actions">
      <label>{t('Saved player list')}
        <select value={selectedId} onChange={event => setSelectedId(event.target.value)}
          aria-label={t('Saved player list')} disabled={opening || (library.desktop && library.activity!==null)}>
          <option value="">{t('Choose a saved player list…')}</option>
          {library.items.map(item => <option key={item.id} value={item.id}>
            {item.fileName} ({item.playerCount} {t('players')})
          </option>)}
        </select>
      </label>
      <Button variant="primary" disabled={!selectedId || opening || (library.desktop && library.activity!==null)} onClick={() => void openSaved()}>
        {t(opening ? 'Opening saved list…' : 'Open saved list')}
      </Button>
    </div>}
    {library.error && <><p role="alert">{t(library.desktop?library.error:'Could not open this saved player list. Check browser storage and try again.')}</p>{library.desktop&&<Button onClick={()=>void library.retry()}>{t('Retry')}</Button>}</>}
  </Surface>;
}

export default memo(SavedSquadRosterPicker);
