import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import NativePersonProfile from './NativePersonProfile';
import { Button } from '@managerhub/ui';
import { NATIVE_ENTITY_KINDS, type NativeEntityKind, type NativeIdentityPage } from './native-contract';
import { nativeSelection, nativeSelectionError } from './native-transport';
import '../../i18n/register-save-db-i18n';
import '../save-library/save-database-explorer.css';

const PAGE_SIZE = 50;
const LABELS: Record<NativeEntityKind, string> = {
  player: 'Players', staff: 'Staff', club: 'Clubs', team: 'Teams', stadium: 'Stadiums', nation: 'Nations', competition: 'Competitions'
};

export default function NativeIdentityPreview({ id }: { readonly id: string }) {
  const { t } = useTranslation();
  const selectId = useId();
  const [kind, setKind] = useState<NativeEntityKind>('player');
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<NativeIdentityPage | null>(null);
  const profileTrigger = useRef<HTMLButtonElement | null>(null);
  const [selectedUid, setSelectedUid] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    void nativeSelection.page(id, kind, offset, PAGE_SIZE).then(result => {
      if (current) { setPage(result); setError(null); }
    }).catch(err => {
      if (current) { setPage(null); setError(nativeSelectionError(err)); }
    });
    return () => { current = false; };
  }, [id, kind, offset]);

  const active = page?.id === id && page.kind === kind && page.offset === offset ? page : null;
  const move = (next: number) => { setError(null); setSelectedUid(null); setOffset(next); };
  return <div className="native-save-selection__identities">
    <div className="native-save-selection__head">
      <label htmlFor={selectId}>{t('Identity type')}</label>
      <select id={selectId} value={kind} onChange={event => {
        setError(null); setSelectedUid(null); setKind(event.target.value as NativeEntityKind); setOffset(0);
      }}>
        {NATIVE_ENTITY_KINDS.map(value => <option key={value} value={value}>{t(LABELS[value])}</option>)}
      </select>
      <Button variant="quiet" disabled={offset === 0 || !active} onClick={() => move(Math.max(0, offset - PAGE_SIZE))}>{t('Previous page')}</Button>
      <Button variant="quiet" disabled={!active || offset + PAGE_SIZE >= active.total} onClick={() => move(offset + PAGE_SIZE)}>{t('Next page')}</Button>
      {active && active.total > 0 && <span role="status">{t('Records {{first}}–{{last}} of {{total}}', { first: offset + 1, last: offset + active.records.length, total: active.total })}</span>}
    </div>
    {error && <p role="alert">{t(error)}</p>}
    {!error && !active && <p role="status">{t('Loading identity page…')}</p>}
    {!error && active?.total === 0 && <p>{t('No indexed records')}</p>}
    {active && active.total > 0 && <div className="native-save-selection__table"><table className="save-db-table">
        <thead><tr><th scope="col">{t('UID')}</th><th scope="col">{t('Name')}</th></tr></thead>
        <tbody>{active.records.map(row => <tr key={row.uid}><td>{row.uid}</td><td>{kind === 'player' || kind === 'staff'
          ? <Button variant="quiet" aria-pressed={selectedUid === row.uid} onClick={event => { profileTrigger.current = event.currentTarget; setSelectedUid(row.uid); }}>{row.name ?? row.uid}</Button>
          : row.name ?? '—'}</td></tr>)}</tbody>
      </table></div>}
    {active && selectedUid !== null && (kind === 'player' || kind === 'staff') &&
      <NativePersonProfile key={`${id}:${kind}:${selectedUid}`} id={id} kind={kind} uid={selectedUid} onClose={() => { setSelectedUid(null); profileTrigger.current?.focus(); }}/>}
  </div>;
}
