import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import type { DecodedSaveDatabase } from '@managerhub/domain/fm2013-offline';
import { ReportPagination, reportPage } from '../ReportPagination';
import { canOpenEditorRecord, type EditorRecordState, type EditorRecordTarget } from './editor-records';

interface Props {
  readonly database: DecodedSaveDatabase;
  readonly clubUid: number;
  readonly recordState: EditorRecordState | null;
  readonly onOpen: (record: EditorRecordTarget) => void;
}

export function ClubRelatedRecords({ database, clubUid, recordState, onOpen }: Props) {
  const { t } = useTranslation();
  const [kind, setKind] = useState<'player' | 'staff'>('player');
  const [page, setPage] = useState(0);
  const rows = useMemo(() => (kind === 'player' ? database.players : database.staff)
    .filter(record => record.clubUid === clubUid), [database.players, database.staff, clubUid, kind]);
  const range = reportPage(rows.length, page, 20);
  return <>
    <label className="editor-field">
      <span>{t('Record type')}</span>
      <select value={kind} onChange={event => { setKind(event.currentTarget.value === 'staff' ? 'staff' : 'player'); setPage(0); }}>
        <option value="player">{t('Players')}</option>
        <option value="staff">{t('Staff')}</option>
      </select>
    </label>
    {rows.length > 0 ? <div className="editor-diff-wrap">
      <table className="save-db-table" aria-label={t('Related records')}>
        <thead><tr><th scope="col">{t('Name')}</th><th scope="col">{t('UID')}</th><th scope="col">{t('Edit')}</th></tr></thead>
        <tbody>{rows.slice(range.start, range.end).map(row => {
          const target = { kind, uid: row.uid };
          return <tr key={row.uid}><td>{row.displayName}</td><td>{row.uid}</td><td>
            <Button type="button" disabled={!canOpenEditorRecord(recordState, target)}
              onClick={() => onOpen(target)}>{t('Edit')}</Button>
          </td></tr>;
        })}</tbody>
      </table>
    </div> : <p className="editor-notice">{t('No related records in this save.')}</p>}
    <ReportPagination label={t('Related records')} range={range} onChange={setPage}/>
  </>;
}
