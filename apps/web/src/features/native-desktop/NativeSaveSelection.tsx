import { lazy, Suspense, useCallback, useEffect, useImperativeHandle, useRef, useState, type Ref, type SetStateAction } from 'react';
import { listen } from '@tauri-apps/api/event';
import { useTranslation } from 'react-i18next';
import { Button, Icon, Surface } from '@managerhub/ui';
import type { DecodedSaveMode } from '@managerhub/domain/fm2013-offline';
import { formatBytes } from '@managerhub/domain/format-bytes';
import { nativeSelection, nativeSelectionError, type NativeSourceSelection } from './native-transport';
import { registerTranslationBundle } from '../../i18n';
import type { DraftAction } from './native-draft-contract';
import nativeVi from '../../i18n/native-desktop-vi';
import '../../i18n/register-save-db-i18n';
import './native-selection.css';
import NativeRecoveryStatus from './NativeRecoveryStatus';

registerTranslationBundle(nativeVi);
const NativeMassEdit = lazy(() => import('./NativeMassEdit'));
const NativeDraftChanges = lazy(() => import('./NativeDraftChanges'));
const NativeIdentityPreview = lazy(() => import('./NativeIdentityPreview'));
type OperationPhase = 'file' | 'context' | 'connection';
const EMPTY_IDS:string[]=[];
const sameCareer = (before: NativeSourceSelection, after: NativeSourceSelection) =>
  before.sessionId === after.sessionId && before.source.sha256 === after.source.sha256 &&
  before.source.path === after.source.path;

export default function NativeSaveSelection({
  selected, onChange, onBusyChange, beforeOpen, rebuildRef, legacyResident, legacyBusy, onUnloadLegacy, browse, playersOnly, initialPlayerUid, onBrowse, onOpenSquad
}: {
  readonly selected: NativeSourceSelection | null | undefined;
  readonly onChange: (selection: NativeSourceSelection | null | undefined) => void;
  readonly onBusyChange: (busy: boolean) => void;
  readonly beforeOpen: () => boolean;
  readonly rebuildRef?: Ref<(sha256: string) => void>;
  readonly legacyResident: boolean;
  readonly legacyBusy: boolean;
  readonly onUnloadLegacy: () => void;
  readonly browse: boolean;
  readonly playersOnly?: boolean;
  readonly initialPlayerUid?: number;
  readonly onBrowse: () => void;
  readonly onOpenSquad:()=>void;
}) {
  const { t } = useTranslation();
  const [phase, setPhase] = useState<OperationPhase | null>(null);
  const busy = phase !== null;
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [showMass, setShowMass] = useState(false);
  const [showChanges, setShowChanges] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [shortlist,setShortlist]=useState<{sessionId:string|null;ids:string[]}>({sessionId:null,ids:[]});
  const sessionId=selected?.sessionId??null;
  const candidateIds=shortlist.sessionId===sessionId?shortlist.ids:EMPTY_IDS;
  const setCandidateIds=useCallback((next:SetStateAction<string[]>)=>{
    setShortlist(current=>({sessionId,ids:typeof next==='function'?next(current.sessionId===sessionId?current.ids:[]):next}));
  },[sessionId]);
  useEffect(()=>{setShortlist(current=>current.sessionId===sessionId?current:{sessionId,ids:[]});},[sessionId]);
  const pending = useRef(false);
  const revision = useRef(0);
  const mounted = useRef(false);

  const runSelectionOperation = useCallback(async (
    operation: () => Promise<NativeSourceSelection | null | undefined>, phase: OperationPhase = 'context'
  ) => {
    if (pending.current) return;
    pending.current = true;
    revision.current++;
    onBusyChange(true);
    setPhase(phase);
    setError(null);
    try {
      const result = await operation();
      if (mounted.current && result !== undefined) onChange(result);
    } catch (err) {
      // A command can have committed natively before a malformed or lost response.
      // Reconcile the authoritative selection before allowing either source engine to reopen.
      let current: NativeSourceSelection | null | undefined;
      try { current = await nativeSelection.get(); } catch { current = undefined; }
      if (mounted.current) {
        onChange(current);
        setError(nativeSelectionError(err));
      }
    } finally {
      pending.current = false;
      onBusyChange(false);
      if (mounted.current) setPhase(null);
    }
  }, [onBusyChange, onChange]);

  const open = useCallback((expectedSha256?: string) => {
    if (selected?.draftPending) {
      setError('Discard native drafts before closing or opening another save.');
      return;
    }
    if (!beforeOpen()) {
      setError('Unload the browser session and finish any pending operation before native Open.');
      return;
    }
    return runSelectionOperation(async () => {
      const result = await nativeSelection.pick(expectedSha256);
      return result ?? undefined;
    }, 'file');
  }, [beforeOpen, runSelectionOperation, selected?.draftPending]);
  useImperativeHandle(rebuildRef, () => sha256 => { void open(sha256); }, [open]);

  useEffect(() => {
    mounted.current = true;
    let disposed = false;
    const stops: (() => void)[] = [];
    const request = revision.current;
    void nativeSelection.get().then(result => {
      if (!disposed && request === revision.current && !pending.current) onChange(result);
    }).catch(err => {
      if (!disposed && request === revision.current) setError(nativeSelectionError(err));
    });
    void listen('managerhub-open-requested', () => void open()).then(stop => {
      if (disposed) stop();
      else stops.push(stop);
    }).catch(err => {
      if (!disposed) setError(nativeSelectionError(err));
    });
    void listen('managerhub-drafts-block-close', () => setError('Finish the native operation or discard drafts before closing.')).then(stop => {
      if (disposed) stop(); else stops.push(stop);
    }).catch(err => { if (!disposed) setError(nativeSelectionError(err)); });
    return () => {
      disposed = true;
      mounted.current = false;
      stops.forEach(stop => stop());
    };
  }, [open, onChange]);

  const close = () => selected && runSelectionOperation(async () => {
    await nativeSelection.close(selected.id);
    return null;
  });

  const attachLanguage = () => selected && runSelectionOperation(async () => {
    const result = await nativeSelection.attachLanguage(selected.id);
    if (result) {
      if (BigInt(result.id) <= BigInt(selected.id) || !sameCareer(selected, result) || !result.source.languageDb ||
          result.context.mode !== selected.context.mode || result.context.managedClub?.uid !== selected.context.managedClub?.uid) {
        throw new Error('Malformed native language attachment');
      }
    }
    return result ?? undefined;
  }, 'file');

  const changeContext = (mode: DecodedSaveMode, clubUid: number | null) => selected && runSelectionOperation(async () => {
    const result = await nativeSelection.setContext(selected.id, mode, clubUid);
    const changed = mode !== selected.context.mode || clubUid !== (selected.context.managedClub?.uid ?? null);
    if (!result || !sameCareer(selected, result) ||
        (changed ? BigInt(result.id) <= BigInt(selected.id) : result.id !== selected.id) ||
        result.context.mode !== mode || (result.context.managedClub?.uid ?? null) !== clubUid) {
      throw new Error('Malformed native session context');
    }
    return result;
  });

  const mutateDraft = (operation: (id: string) => Promise<NativeSourceSelection | null>) => selected && runSelectionOperation(async () => {
    const result = await operation(selected.id);
    if (!result || !sameCareer(selected, result) || BigInt(result.id) < BigInt(selected.id) ||
        result.context.mode !== 'editor' || result.context.managedClub?.uid !== selected.context.managedClub?.uid) {
      throw new Error('Malformed native draft mutation');
    }
    return result;
  });
  const applyDraft = (token: string) => void mutateDraft(id => nativeSelection.applyDraft(id, token));
  const draftAction = (action: DraftAction) => {
    setConfirmDiscard(false);
    void mutateDraft(id => nativeSelection.draftAction(id, action));
  };

  const cancel = async () => {
    try {
      await nativeSelection.cancel();
    } catch (err) {
      if (mounted.current) setError(nativeSelectionError(err));
    }
  };

  return <Surface className="native-save-selection">
    <div className="native-save-selection__head">
      <strong>{t('Native save session')}</strong>
      <Button variant="primary" disabled={busy || selected === undefined || legacyResident || legacyBusy || selected?.draftPending} onClick={() => void open()}><Icon name="file" size={16}/>{t('Open local .fm')}</Button>
      {phase === 'file' && <Button variant="quiet" onClick={() => void cancel()}>{t('Cancel')}</Button>}
      {selected && !busy && <Button variant="quiet" onClick={() => void attachLanguage()}>{t(selected.source.languageDb ? 'Replace native language database' : 'Attach native language database')}</Button>}
      {selected && !busy && <Button variant="quiet" disabled={selected.draftPending} onClick={() => void close()}>{t('Close selected file')}</Button>}
    </div>
    <p>{t('Native profiles and session drafts are available. Full module integration is still in progress.')}</p>
    <NativeRecoveryStatus/>
    {legacyResident && <div>
      <p>{t('Unload the browser session before native Open. Original files and saved library records are preserved.')}</p>
      <Button variant="quiet" disabled={busy || legacyBusy || selected === undefined} onClick={onUnloadLegacy}>{t('Unload browser session')}</Button>
    </div>}
    {selected === undefined && !error && <p role="status">{t('Connecting to native session…')}</p>}
    {selected === undefined && error && <Button variant="quiet" disabled={busy} onClick={() => void runSelectionOperation(() => nativeSelection.get(), 'connection')}>{t('Retry native connection')}</Button>}
    {busy && <p role="status" aria-live="polite">{t(phase === 'file' ? 'Indexing selected local file…' : phase === 'connection' ? 'Connecting to native session…' : 'Updating native session…')}</p>}
    {error && <p role="alert">{t(error)}</p>}
    {selected && <div className="native-save-selection__detail">
      <strong>{selected.source.fileName}</strong>
      <span className="native-save-selection__path">{selected.source.path}</span>
      <span>{formatBytes(selected.source.size)} · {t('Archive members: {{count}}', { count: selected.source.memberCount })} · {selected.source.summary?.gameVersion || t('Unknown build')}</span>
      <span>{t('Indexed players: {{players}} · Staff: {{staff}} · Clubs: {{clubs}}', { players: selected.source.database.counts.players, staff: selected.source.database.counts.staff, clubs: selected.source.database.counts.clubs })}</span>
      <span>{t(selected.source.database.checksumVerified ? 'Checksum verified' : 'Structural checksum only; not cryptographically verified')}</span>
      <span>{t('Source file unchanged. Native writing is disabled.')}</span>
      <div className="native-save-selection__head">
        <div role="group" aria-label={t('Global display mode')}>
          {(['realism', 'editor'] as const).map(mode => <Button key={mode} variant={selected.context.mode === mode ? 'primary' : 'quiet'}
            disabled={busy || selected.context.mode === mode} aria-pressed={selected.context.mode === mode}
            onClick={() => void changeContext(mode, selected.context.managedClub?.uid ?? null)}>{t(mode === 'editor' ? 'Editor mode' : 'Realism mode')}</Button>)}
        </div>
        <span role="status">{t('Managed club')}: {selected.context.managedClub ? selected.context.managedClub.name || selected.context.managedClub.uid : t('All clubs')}</span>
        {selected.context.managedClub && <Button variant="quiet" disabled={busy} onClick={() => void changeContext(selected.context.mode, null)}>{t('All clubs')}</Button>}
      </div>
      {browse && !playersOnly && selected.context.mode === 'editor' && !busy && <details open={showMass} onToggle={event => setShowMass(event.currentTarget.open)}>
        <summary>{t('Native mass edit & presets')}</summary>
        {showMass && <Suspense fallback={<p role="status">{t('Loading native draft fields…')}</p>}><NativeMassEdit key={selected.id} id={selected.id} managedClubUid={selected.context.managedClub?.uid ?? null} onApply={applyDraft}/></Suspense>}
      </details>}
      {selected.draftPending && <p role="status">{t('Discard native drafts before closing or opening another save.')}</p>}
      {selected.draft && !busy && <section aria-label={t('Native draft history')}>
        <div className="native-save-selection__head">
          <span>{t('Native draft fields: {{count}}', { count: selected.draft.changedFields })}</span>
          <Button variant="quiet" disabled={!selected.draft.undoCount} onClick={() => draftAction('undo')}>{t('Undo')}</Button>
          <Button variant="quiet" disabled={!selected.draft.redoCount} onClick={() => draftAction('redo')}>{t('Redo')}</Button>
          <Button variant="quiet" disabled={!selected.draftPending} onClick={() => setConfirmDiscard(true)}>{t('Discard native drafts')}</Button>
        </div>
        {selected.draft.historyTruncated && <p>{t('Older undo history was released. Draft values are preserved.')}</p>}
        {confirmDiscard && selected.draftPending && <div>
          <p>{t('Discard all session drafts and their undo history?')}</p>
          <Button variant="primary" onClick={() => draftAction('discard')}>{t('Confirm discard')}</Button>
          <Button variant="quiet" onClick={() => setConfirmDiscard(false)}>{t('Cancel')}</Button>
        </div>}
        {selected.draft.changedFields > 0 && <details open={showChanges} onToggle={event => setShowChanges(event.currentTarget.open)}>
          <summary>{t('Review native draft changes')}</summary>
          {showChanges && <Suspense fallback={<p role="status">{t('Loading native draft fields…')}</p>}><NativeDraftChanges key={selected.id} id={selected.id}/></Suspense>}
        </details>}
      </section>}
      {selected.source.languageDb && <span>{t('Language DB: {{file}} · Language ID {{language}} · Version {{version}}', {
        file: selected.source.languageDb.fileName, language: selected.source.languageDb.languageId, version: selected.source.languageDb.version.toString(16)
      })}</span>}
      {selected.source.managedHumans.length > 0 && <details>
        <summary>{t('Managed humans: {{count}}', { count: selected.source.managedHumans.length })}</summary>
        <ul>{selected.source.managedHumans.map((human, index) => <li key={`${human.personRowId ?? 'summary'}:${index}`}>
          {human.managerName} · {human.clubName}{human.clubUid !== null && ` (${human.clubUid})`}
        </li>)}</ul>
      </details>}
      <div>
        {!browse && <Button variant="quiet" disabled={busy} onClick={onBrowse}>{t('Browse indexed identities')}</Button>}
        {browse && <Suspense fallback={<p role="status">{t('Loading identity page…')}</p>}><NativeIdentityPreview key={`${selected.sessionId}:${playersOnly ? "players" : "all"}`} playersOnly={playersOnly} initialPlayerUid={playersOnly?initialPlayerUid:undefined} candidateIds={candidateIds} setCandidateIds={setCandidateIds} onOpenSquad={onOpenSquad} selection={selected} suspended={busy} onApplyDraft={applyDraft} onManageClub={uid => void changeContext(selected.context.mode, uid)}/></Suspense>}
      </div>
    </div>}
  </Surface>;
}
