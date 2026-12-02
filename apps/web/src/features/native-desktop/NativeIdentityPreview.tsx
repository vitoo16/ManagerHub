import { lazy, Suspense, useEffect, useId, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import { useTranslation } from 'react-i18next';
import NativeEntityProfile from './NativeEntityProfile';
import { Button, SectionTabs } from '@managerhub/ui';
import { formatCurrencyGbp } from '../format-save-values';
import type { NativePersonPage } from './native-person-contract';
import { DEFAULT_NATIVE_QUERY, NATIVE_ENTITY_KINDS, NATIVE_SORTS, signedId, type NativeEntityKind, type NativeIdentityPage, type NativeIdentityQuery, type NativeIdentitySort, type NativeSourceSelection } from './native-contract';
import { nativeSelection, nativeSelectionError, retryNativeRead } from './native-transport';
import '../../i18n/register-save-db-i18n';
import '../../player-workspace.css';
import { MAX_SCOUT_SHORTLIST_PLAYERS } from '@managerhub/domain';
const ScoutShortlistPanel=lazy(()=>import('../player-lab/components/ScoutShortlistPanel'));
import '../save-library/save-database-explorer.css';

const PAGE_SIZE = 50;
const SORT_LABELS: Record<NativeIdentitySort, string> = { uid_asc: 'UID ascending', uid_desc: 'UID descending', name_asc: 'Name ascending', name_desc: 'Name descending' };
const LABELS: Record<NativeEntityKind, string> = {
  player: 'Players', staff: 'Staff', club: 'Clubs', team: 'Teams', stadium: 'Stadiums', nation: 'Nations', competition: 'Competitions'
};

export default function NativeIdentityPreview({ selection, suspended, onManageClub, onApplyDraft, playersOnly = false, initialPlayerUid, candidateIds, setCandidateIds, onOpenSquad }: {
  readonly initialPlayerUid?:number;
  readonly candidateIds:readonly string[]; readonly setCandidateIds:Dispatch<SetStateAction<string[]>>; readonly onOpenSquad:()=>void;
  readonly onApplyDraft: (token: string) => void; readonly playersOnly?: boolean; readonly selection: NativeSourceSelection; readonly suspended: boolean; readonly onManageClub: (uid: number) => void;
}) {
  const { id, context } = selection;
  const managedClub = context.managedClub;
  const { t } = useTranslation();
  const selectId = useId();
  const queryForm = useRef<HTMLFormElement>(null);
  const searchId = useId();
  const clubId = useId();
  const sortId = useId();
  const [section,setSection]=useState<'browse'|'shortlist'>('browse');
  const sectionId=useId();
  const initialSearch=playersOnly&&initialPlayerUid!==undefined?String(initialPlayerUid):'';
  const [search,setSearch]=useState(initialSearch);
  const [club, setClub] = useState('');
  const [sort, setSort] = useState<NativeIdentitySort>('uid_asc');
  const [query, setQuery] = useState<NativeIdentityQuery>({...DEFAULT_NATIVE_QUERY,search:initialSearch});
  const [kind, setKind] = useState<NativeEntityKind>('player');
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<NativeIdentityPage | NativePersonPage | null>(null);
  const profileTrigger = useRef<HTMLButtonElement | null>(null);
  const [selectedUid, setSelectedUid] = useState<number | null>(playersOnly?initialPlayerUid??null:null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if(suspended||(playersOnly&&section==='shortlist')) return;
    if(page?.id===id&&page.kind===kind&&page.offset===offset&&page.query.search===query.search&&
      page.query.clubUid===query.clubUid&&page.query.sort===query.sort)return;
    let current = true;
    void retryNativeRead<NativeIdentityPage|NativePersonPage>(()=>kind==='player'||kind==='staff'?
      nativeSelection.people(id,kind,offset,PAGE_SIZE,query):nativeSelection.page(id,kind,offset,PAGE_SIZE,query),()=>current).then(result => {
      if (current) { setPage(result); setError(null); }
    }).catch(err => {
      if (current) { setPage(null); setError(nativeSelectionError(err)); }
    });
    return () => { current = false; };
  }, [id,kind,offset,query,suspended,playersOnly,section,page]);

  const active = !suspended && page?.id === id && page.kind === kind && page.offset === offset ? page : null;
  const loading = suspended || (!active && !error);
  const selectedId=selectedUid===null?null:selection.source.sha256.slice(0,12)+':'+selectedUid;
  const openCandidate=(playerId:string)=>{setSelectedUid(Number(playerId.slice(13)));setSection('browse');};
  const personKind = kind === 'player' || kind === 'staff';
  const clubFilter = kind === 'player' || kind === 'staff' || kind === 'team';
  const clubUid = club.trim() === '' ? null : Number(club);
  const validClub = !clubFilter || clubUid === null || (/^-?\d+$/u.test(club.trim()) && signedId(clubUid));
  const resetPage = () => { setError(null); setSelectedUid(null); setPage(null); };
  const move = (next: number) => { resetPage(); setOffset(next); };
  const submit = (next: NativeIdentityQuery) => { resetPage(); setOffset(0); setQuery(next); };
  const browseClub = (uid: number, nextKind: 'player' | 'staff' | 'team') => {
    setKind(nextKind); setClub(String(uid)); setSearch(''); setSort('uid_asc');
    submit({ ...DEFAULT_NATIVE_QUERY, clubUid: uid });
    queryForm.current?.focus();
  };
  if (suspended) return null;
  return <div className="native-save-selection__identities">
    {playersOnly&&<SectionTabs id={sectionId} label={t('Player Lab')} active={section} onChange={setSection}
      items={[{id:'browse',label:t('Players')},{id:'shortlist',label:t('Scouting shortlist')+' ('+candidateIds.length+')'}]}/>}
    {playersOnly&&section==='shortlist'?<div role="tabpanel" id={sectionId+'-panel'} aria-labelledby={sectionId+'-tab-shortlist'}>
      <Suspense fallback={<p role="status">{t('Loading…')}</p>}><ScoutShortlistPanel key={id} native={selection}
        selected={selectedId?{id:selectedId}:null} candidateIds={candidateIds} setCandidateIds={setCandidateIds} onSelectPlayer={openCandidate}/></Suspense>
    </div>:<div className="native-identity-browse" role={playersOnly?'tabpanel':undefined} id={playersOnly?sectionId+'-panel':undefined} aria-labelledby={playersOnly?sectionId+'-tab-browse':undefined}>
    <form ref={queryForm} tabIndex={-1} aria-label={t('Browse indexed identities')} className="native-save-selection__head" onSubmit={event => {
      event.preventDefault();
      if (validClub && !loading) submit({ search: search.trim(), clubUid: clubFilter ? clubUid : null, sort });
    }}>
      {!playersOnly && <><label htmlFor={selectId}>{t('Identity type')}</label>
      <select disabled={loading} id={selectId} value={kind} onChange={event => {
        const next = event.target.value as NativeEntityKind;
        setKind(next); setClub(''); submit({ ...query, clubUid: null });
      }}>
        {NATIVE_ENTITY_KINDS.map(value => <option key={value} value={value}>{t(LABELS[value])}</option>)}
      </select></>}
      <label htmlFor={searchId}>{t('Search name or UID')}</label>
      <input id={searchId} type="search" maxLength={128} value={search} onChange={event => setSearch(event.target.value)} disabled={loading}/>
      {clubFilter && <>
        <label htmlFor={clubId}>{t('Filter by club UID')}</label>
        <input id={clubId} inputMode="numeric" maxLength={11} value={club} aria-invalid={!validClub} onChange={event => setClub(event.target.value)} disabled={loading}/>
      </>}
      <label htmlFor={sortId}>{t('Sort by')}</label>
      <select id={sortId} value={sort} onChange={event => setSort(event.target.value as NativeIdentitySort)} disabled={loading}>
        {NATIVE_SORTS.map(value => <option key={value} value={value}>{t(SORT_LABELS[value])}</option>)}
      </select>
      <Button type="submit" variant="quiet" disabled={!validClub || loading}>{t('Apply native query')}</Button>
      {managedClub && <Button type="button" variant="quiet" disabled={loading}
        onClick={() => browseClub(managedClub.uid, 'player')}>{t('Browse managed club players')}</Button>}
      <Button type="button" variant="quiet" disabled={loading} onClick={() => {
        setSearch(''); setClub(''); setSort('uid_asc'); submit({ ...DEFAULT_NATIVE_QUERY });
      }}>{t('Reset native query')}</Button>
    </form>
    <div className="native-save-selection__head">
      <Button variant="quiet" disabled={offset === 0 || !active} onClick={() => move(Math.max(0, offset - PAGE_SIZE))}>{t('Previous page')}</Button>
      <Button variant="quiet" disabled={!active || offset + PAGE_SIZE >= active.total} onClick={() => move(offset + PAGE_SIZE)}>{t('Next page')}</Button>
      {active && active.total > 0 && <span role="status">{t('Records {{first}}–{{last}} of {{total}}', { first: offset + 1, last: offset + active.records.length, total: active.total })}</span>}
    </div>
    {error && <p role="alert">{t(error)}</p>}
    {!error && !active && <p role="status">{t('Loading identity page…')}</p>}
    {!error && active?.total === 0 && <p>{t('No indexed records')}</p>}
    {active && active.total > 0 && <div className="native-save-selection__table"><table className="save-db-table">
        <thead><tr><th scope="col">{t('UID')}</th><th scope="col">{t('Name')}</th>
          {personKind && <><th scope="col">{t('Age')}</th><th scope="col">{t('Club')}</th>
            <th scope="col">{t('Primary nation')}</th><th scope="col">{t(kind === 'player' ? 'Position' : 'Job code')}</th>
            <th scope="col">{t('Weekly wage')}</th><th scope="col">{t('Contract expiry')}</th></>}
        </tr></thead>
        <tbody>{active.records.map(record => {
          const row = 'identity' in record ? record.identity : record;
          return <tr key={row.uid}><td>{row.uid}</td><td><Button variant="quiet" aria-pressed={selectedUid === row.uid} onClick={event => { profileTrigger.current = event.currentTarget; setSelectedUid(row.uid); }}>{row.name ?? row.uid}</Button></td>
            {'identity' in record && <>
              <td>{record.calendarAge ?? '—'}</td><td>{record.clubName ?? record.identity.clubUid ?? '—'}</td>
              <td>{record.primaryNationName ?? record.primaryNationUid ?? '—'}</td>
              <td>{record.personKind === 'player' ? record.positionSummary : record.jobType ?? '—'}</td>
              <td>{formatCurrencyGbp(record.weeklyWageGbp)}</td><td>{record.contractExpiresAt ?? '—'}</td>
            </>}
          </tr>;
        })}</tbody>
      </table></div>}
    {active && selectedUid !== null && (playersOnly || active.records.some(row => ('identity' in row ? row.identity.uid : row.uid) === selectedUid)) &&
      <>
      {playersOnly&&selectedId&&<div className="native-save-selection__head native-scout-actions">
        <Button variant={candidateIds.includes(selectedId)?'quiet':'primary'} disabled={!candidateIds.includes(selectedId)&&candidateIds.length>=MAX_SCOUT_SHORTLIST_PLAYERS}
          onClick={()=>setCandidateIds(ids=>ids.includes(selectedId)?ids.filter(value=>value!==selectedId):ids.length<MAX_SCOUT_SHORTLIST_PLAYERS?[...ids,selectedId]:ids)}>
          {t(candidateIds.includes(selectedId)?'Remove selected player from shortlist':'Add selected player to shortlist')}
        </Button>
        <Button variant="quiet" onClick={()=>setSection('shortlist')}>{t('Scouting shortlist')} · {candidateIds.length}/50</Button>
      </div>}
      <NativeEntityProfile selection={selection} onOpenSquad={onOpenSquad} key={`${id}:${kind}:${selectedUid}`} id={id} kind={kind} uid={selectedUid} mode={context.mode} managedClubUid={context.managedClub?.uid ?? null} onManageClub={onManageClub} onApplyDraft={onApplyDraft} onBrowseClub={browseClub} onClose={() => { setSelectedUid(null); profileTrigger.current?.focus(); }}/></>}
    </div>}
  </div>;
}
