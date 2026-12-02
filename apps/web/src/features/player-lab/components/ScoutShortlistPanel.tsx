import ArtifactBackupControls from '../../native-desktop/ArtifactBackupControls';
import { ReportPagination, reportPage } from '../../ReportPagination';
import { lazy, memo, Suspense, useCallback, useEffect, useId, useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import { useTranslation } from 'react-i18next';
import type { PlayerDataset, PlayerExport } from '@managerhub/domain';
import {
  createSavedScoutShortlist, createScoutShortlistCsv, MAX_SCOUT_SHORTLIST_PLAYERS,
  restoreSavedScoutShortlist, SCOUT_SHORTLIST_STORAGE_PREFIX,
  scoutShortlistFilename, scoutShortlistStorageKey
} from '@managerhub/domain';
import { Button, Icon, SectionTabs, Surface } from '@managerhub/ui';
import { useReportExport } from '../../../useReportExport';
import '../../../i18n/register-workbench-i18n';
import type { NativeSourceSelection } from '../../native-desktop/native-contract';
import { forgetNativeScout, nativeScoutCsv, restoreNativeScout, saveNativeScout } from '../../native-desktop/native-scout-storage';
import { artifactRestoreNotice,LEGACY_ARTIFACT_CONFIRM } from '../../native-desktop/native-artifact-storage';
import { useNativeScout } from '../../native-desktop/useNativeScout';
import NativeScoutStatus from '../../native-desktop/NativeScoutStatus';
const ScoutRoleComparison = lazy(() => import('./ScoutRoleComparison'));
const ScoutClubScenario = lazy(() => import('./ScoutClubScenario'));

const SHORTLIST_SECTIONS = [
  { id: 'candidates', label: 'Shortlisted players' },
  { id: 'roles', label: 'Candidate role comparison' },
  { id: 'club', label: 'Club-group recruitment scenario' }
] as const;
type ShortlistSection = typeof SHORTLIST_SECTIONS[number]['id'];
const CANDIDATES_PER_PAGE = 8;

type Props = ({dataset:PlayerDataset;native?:never}|{native:NativeSourceSelection;dataset?:never}) & {
  selected:Pick<PlayerExport,'id'>|null;
  candidateIds: readonly string[];
  setCandidateIds: Dispatch<SetStateAction<string[]>>;
  onSelectPlayer: (id: string) => void;
};

/** All persistence is an explicit user action. Changing the imported roster remounts this panel. */
function ScoutShortlistPanel({ dataset, native, selected, candidateIds, setCandidateIds, onSelectPlayer }: Props) {
  const { t } = useTranslation();
  const sectionId = useId();
  const [section, setSection] = useState<ShortlistSection>('candidates');
  const [visited, setVisited] = useState<ReadonlySet<ShortlistSection>>(() => new Set(['candidates']));
  const [candidatePage, setCandidatePage] = useState(0);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const {exporting, exportError, exportNotice, exportReport} = useReportExport('Could not export shortlist. Current selections are unchanged.', native?.id ?? dataset);
  const [confirmForget, setConfirmForget] = useState(false);
  const mountedRef = useRef(true);
  const nativeId=useRef(native?.id);nativeId.current=native?.id;
  const isCurrent=useCallback(()=>mountedRef.current&&nativeId.current===native?.id,[native?.id]);
  useEffect(() => {
    mountedRef.current = true;
    return () => { mountedRef.current = false; };
  }, []);

  const playerById = useMemo(
    () => new Map(dataset?.players.map(player => [player.id, player] as const) ?? []),
    [dataset]
  );
  const browserCandidates = useMemo(() => candidateIds.flatMap(id => {
    const candidate = playerById.get(id);
    return candidate ? [candidate] : [];
  }), [candidateIds, playerById]);
  const query=useNativeScout<'shortlist'>(native,native?{kind:'shortlist',ids:candidateIds}:null);
  const candidates=native?query.data?.rows.map(row=>row.player)??[]:browserCandidates;
  const selectedAlready = selected !== null && candidateIds.includes(selected.id);
  const activeSection = candidateIds.length > 0 ? section : 'candidates';
  const range = reportPage(candidates.length, candidatePage, CANDIDATES_PER_PAGE);
  const openSection = (next: ShortlistSection) => {
    setSection(next);
    setVisited(current => current.has(next) ? current : new Set([...current, next]));
  };

  const toggleCandidate = useCallback(() => {
    if (!selected || busy) return;
    setNotice(null);
    setConfirmForget(false);
    if (candidateIds.includes(selected.id)) {
      setCandidateIds(ids => ids.filter(id => id !== selected.id));
    } else if (candidateIds.length >= MAX_SCOUT_SHORTLIST_PLAYERS) {
      setNotice('The shortlist supports up to 50 players per export.');
    } else {
      setCandidateIds(ids => ids.includes(selected.id) || ids.length >= MAX_SCOUT_SHORTLIST_PLAYERS
        ? ids : [...ids, selected.id]);
    }
  }, [selected, candidateIds, busy, setCandidateIds]);

  const save = useCallback(async () => {
    setBusy(true); setNotice(null); setConfirmForget(false);
    try {
      if(native) await saveNativeScout(native,candidateIds,isCurrent);
      else if(dataset){
        const record=await createSavedScoutShortlist(dataset,candidateIds);
        localStorage.setItem(SCOUT_SHORTLIST_STORAGE_PREFIX+record.rosterSha256,JSON.stringify(record));
      }
      if (isCurrent()) setNotice(native?'Shortlist saved on this device for this exact save.':'Shortlist saved on this browser for this exact player export.');
    } catch {
      if (isCurrent()) setNotice(native?'Could not save shortlist. Check device storage.':'Could not save shortlist. Check browser storage permissions.');
    } finally { if (mountedRef.current) setBusy(false); }
  }, [dataset,native,candidateIds,isCurrent]);

  const restore = useCallback(async () => {
    setBusy(true); setNotice(null); setConfirmForget(false);
    try {
      const raw = native ? null : localStorage.getItem(await scoutShortlistStorageKey(dataset!));
      const saved = native
        ? await restoreNativeScout(native,isCurrent,()=>window.confirm(t(LEGACY_ARTIFACT_CONFIRM)))
        : raw===null ? null : await restoreSavedScoutShortlist(raw,dataset!);
      if (!saved) {
        if (isCurrent()) setNotice('No saved shortlist exists for this player export.');
        return;
      }
      if (isCurrent()) {
        setCandidateIds([...saved.playerIds]);
        setNotice('Saved shortlist restored.');
      }
    } catch(error) {
      if(isCurrent())setNotice(artifactRestoreNotice(error,'Saved shortlist is invalid or unavailable. Current selections were not changed.'));
    } finally { if (mountedRef.current) setBusy(false); }
  }, [dataset,native,setCandidateIds,isCurrent,t]);

  const forget = useCallback(async () => {
    setBusy(true); setNotice(null);
    try {
      if(native)await forgetNativeScout(native,isCurrent);
      else localStorage.removeItem(await scoutShortlistStorageKey(dataset!));
      if (isCurrent()) setNotice('Saved shortlist removed. Current selections remain available in this session.');
    } catch {
      if (isCurrent()) setNotice(native?'Could not remove saved shortlist from device storage.':'Could not remove saved shortlist from browser storage.');
    } finally {
      if (mountedRef.current) {
        setBusy(false);
        setConfirmForget(false);
      }
    }
  }, [dataset,native,isCurrent]);

  const exportCsv = async () => {
    if (!candidateIds.length || (native && !query.data)) return;
    setNotice(null);
    const saved = await exportReport(() => native ? nativeScoutCsv(native, query.data!.rows) : createScoutShortlistCsv(dataset!, candidateIds),
      scoutShortlistFilename(native?.source.fileName ?? dataset!.fileName));
    if (saved && isCurrent()) setNotice('Shortlist CSV prepared. Scores are provisional role-fit heuristics, not CA/PA or transfer values.');
  };

  return <Surface className="scout-shortlist" role="region" aria-label={t('Scouting shortlist')}>
    <div className="scout-shortlist__heading">
      <div>
        <h2>{t('Scouting shortlist')}</h2>
        <p>{t('Mark candidates from this export, compare them in Player Lab and export a provisional scouting list.')}</p>
      </div>
      <span className="scout-shortlist__count">{candidateIds.length} / {MAX_SCOUT_SHORTLIST_PLAYERS}</span>
    </div>
    <div className="scout-shortlist__actions">
      <Button disabled={!selected || busy} variant={selectedAlready ? 'quiet' : 'primary'} onClick={toggleCandidate}>
        <Icon name={selectedAlready ? 'trash' : 'plus'} size={14}/>
        {t(selectedAlready ? 'Remove selected player from shortlist' : 'Add selected player to shortlist')}
      </Button>
      <Button disabled={busy} onClick={() => void save()}>{t('Save shortlist locally')}</Button>
      <Button variant="quiet" disabled={busy} onClick={() => void restore()}>{t('Restore saved shortlist')}</Button>
      <Button variant="quiet" disabled={busy || exporting || !candidateIds.length || (!!native&&!query.data)} onClick={exportCsv}>
        <Icon name="download" size={14}/>{t('Export shortlist CSV')}
      </Button>
      {confirmForget ? <>
        <Button variant="danger" disabled={busy} onClick={() => void forget()}>{t('Confirm delete saved shortlist')}</Button>
        <Button variant="quiet" disabled={busy} onClick={() => setConfirmForget(false)}>{t('Cancel')}</Button>
      </> : <Button variant="quiet" disabled={busy} onClick={() => { setConfirmForget(true); setNotice(null); }}>
        {t('Forget saved shortlist')}
      </Button>}
    </div>
    <ArtifactBackupControls kind="scout_shortlist" native={native} dataset={dataset} disabled={busy || exporting} onBusyChange={setBusy}/>
    <SectionTabs<ShortlistSection> id={sectionId} label={t('Shortlist sections')}
      items={SHORTLIST_SECTIONS.filter(item => candidateIds.length > 0 || item.id === 'candidates').map(item => ({ ...item, label: t(item.label) }))}
      active={activeSection} onChange={openSection}/>
    <div className="scout-shortlist__panel" role="tabpanel" id={sectionId + '-panel'}
      aria-labelledby={sectionId + '-tab-' + activeSection}>
      {activeSection !== 'candidates' && <NativeScoutStatus {...query}/>}
      {activeSection === 'candidates' && <>
    <NativeScoutStatus {...query}/>
    {candidates.length ? <ul className="scout-shortlist__candidates">
      {candidates.slice(range.start, range.end).map(candidate => <li key={candidate.id}>
        <div><strong>{candidate.name}</strong><small>{candidate.position ?? t('Unknown position')} · {candidate.club ?? t('Unknown club')}</small></div>
        <Button variant="quiet" onClick={() => onSelectPlayer(candidate.id)}>{t('View scouting report')}</Button>
      </li>)}
    </ul> : !query.loading&&!query.error&&<p className="scout-shortlist__empty">{t('No candidates selected. Choose a player from the list, then add them here.')}</p>}
        <ReportPagination label={t('Shortlist page')} range={range} onChange={setCandidatePage}/>
      </>}
      <Suspense fallback={<p role="status">{t('Loading…')}</p>}>
        {candidates.length > 0 && visited.has('roles') && <div hidden={activeSection !== 'roles'}>
          <ScoutRoleComparison candidates={candidates} players={dataset?.players} native={native} enabled={activeSection==='roles'}
            selected={selected} onSelectPlayer={onSelectPlayer}/>
        </div>}
        {candidates.length > 0 && visited.has('club') && <div hidden={activeSection !== 'club'}>
          <ScoutClubScenario players={dataset?.players} native={native} enabled={activeSection==='club'} candidates={candidates}/>
        </div>}
      </Suspense>
    </div>
    {exportError && <p role="alert">{t(exportError)}</p>}
    {exportNotice && <p role="status">{t(exportNotice)}</p>}
    {notice && <p className="scout-shortlist__notice" role="status" aria-live="polite">{t(notice)}</p>}
    <p className="scout-shortlist__privacy"><Icon name="shield" size={14}/>{t('Only source-bound player IDs are saved locally. Player names, attributes and original files are not duplicated in shortlist storage.')}</p>
  </Surface>;
}

export default memo(ScoutShortlistPanel);
