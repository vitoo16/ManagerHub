import { memo, useId, useRef, type ChangeEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { PlayerDataset } from '@managerhub/domain';
import { Button, Icon, Status } from '@managerhub/ui';

import type { PlayerLibraryActivity as Activity } from '../../native-desktop/native-player-library';
type Props = {
  dataset: PlayerDataset | null;
  importing: boolean;
  savedCurrent: boolean;
  activity: Activity;
  desktop: boolean;
  ready: boolean;
  onFile: (event: ChangeEvent<HTMLInputElement>) => void;
  onSave: () => void;
  onClear: () => void;
};

function PlayerImportToolbar({ dataset, importing, savedCurrent, activity, desktop, ready, onFile, onSave, onClear }: Props) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);
  const fileInputId = useId();
  const isDecoded = dataset?.source === 'decoded_save';

  return <div className="player-lab-header">
    <div>
      <label htmlFor={fileInputId} className="visually-hidden">{t('Select a player export file')}</label>
      <input id={fileInputId} ref={inputRef} type="file"
        accept=".csv,.tsv,.txt,.html,.htm,text/csv,text/tab-separated-values,text/html"
        className="visually-hidden" onChange={onFile}/>
      <Button variant={isDecoded ? 'default' : 'primary'} disabled={importing} onClick={() => inputRef.current?.click()}>
        <Icon name="plus" size={16}/>{t(importing ? 'Importing player data…' : isDecoded ? 'Optional: import HTML / CSV export' : dataset ? 'Replace player export' : 'Import player CSV / HTML')}
      </Button>
      {dataset && !isDecoded && <Button disabled={savedCurrent || activity !== null || (desktop && !ready)} onClick={onSave}>
        <Icon name="download" size={16}/>{t(savedCurrent ? (desktop?'Saved on this device':'Saved to this browser') : activity === 'saving' ? 'Saving…' : desktop?'Save on this device':'Save on this browser')}
      </Button>}
      {dataset && <Button variant="quiet" onClick={onClear}>
        <Icon name="trash" size={16}/> {t("Clear session")}
      </Button>}
    </div>
    <Status tone={importing ? 'warning' : isDecoded ? 'positive' : 'info'}>
      {t(importing ? 'Analyzing export in the background…' : isDecoded
        ? dataset.saveVerification === 'verified' ? 'Decoded from save · Verified' : 'Research-only decode · Not independently verified'
        : dataset ? 'Export loaded in this session' : 'No data uploaded')}
    </Status>
  </div>;
}

export default memo(PlayerImportToolbar);
