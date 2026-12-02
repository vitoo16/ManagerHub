import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@managerhub/ui';
import { draftFieldLabel } from '../save-session/draft-field-label';
import type { DraftPage } from './native-draft-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';

const PAGE = 50;
export default function NativeDraftChanges({ id }: { readonly id: string }) {
  const { t } = useTranslation();
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<DraftPage | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    void nativeSelection.draftChanges(id, offset, PAGE).then(result => {
      if (current) { setPage(result); setError(null); }
    }).catch(err => { if (current) setError(nativeSelectionError(err)); });
    return () => { current = false; };
  }, [id, offset]);
  const active = page?.id === id && page.offset === offset ? page : null;
  return <>
    {error && <p role="alert">{t(error)}</p>}
    {!active && !error && <p role="status">{t('Loading native draft fields…')}</p>}
    {active && <>
      <div className="native-save-selection__head">
        <Button variant="quiet" disabled={!offset} onClick={() => setOffset(offset - PAGE)}>{t('Previous page')}</Button>
        <Button variant="quiet" disabled={offset + PAGE >= active.total} onClick={() => setOffset(offset + PAGE)}>{t('Next page')}</Button>
        <span>{t('Records {{first}}–{{last}} of {{total}}', { first: active.total ? offset + 1 : 0, last: offset + active.changes.length, total: active.total })}</span>
      </div>
      <div className="native-save-selection__table"><table className="save-db-table">
        <thead><tr><th scope="col">{t('Identity type')}</th><th scope="col">{t('UID')}</th><th scope="col">{t('Draft field')}</th><th scope="col">{t('Source value')}</th><th scope="col">{t('Draft value')}</th></tr></thead>
        <tbody>{active.changes.map(item => <tr key={JSON.stringify([item.kind, item.uid, item.field])}>
          <td>{t({ player: 'Players', staff: 'Staff', club: 'Clubs', stadium: 'Stadiums' }[item.kind])}</td><td>{item.uid}</td>
          <th scope="row">{t(draftFieldLabel({ entityKind: item.kind, field: item.field }))}</th><td>{item.original}</td><td>{item.value}</td>
        </tr>)}</tbody>
      </table></div>
    </>}
  </>;
}
