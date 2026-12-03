import { isTauri } from '@tauri-apps/api/core';
import { useAppPreferences } from './useAppPreferences';
import type { PreferenceStartup } from './preferences';
import { useTranslation } from 'react-i18next';
import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createDefaultSquadPlans, type SquadPlanKey, type SquadPlans } from '@managerhub/domain/squad-plan-state';
import { defaultTacticalScenarios, tacticalScenarioForFormation, type TacticalAdjustmentHistory } from '@managerhub/domain/tactical-state';
import type { TacticalScenarios } from '@managerhub/domain/tactical-scenarios';
import type { SaveIdentity, WorkspaceKey } from '@managerhub/domain/types';
import type { SaveInspectionResult } from '@managerhub/domain/save-library';
import type { PlayerDataset } from '@managerhub/domain';
import type {
  DecodedSaveDatabase,
  DecodedSaveMode,
  EditorTransactionState,
  FM2013DecodeProgress,
  Fm2013LangDbLookup,
  SaveDraftOverlay
} from '@managerhub/domain/fm2013-offline';
import { canOpenEditorRecord, closeEditorRecord, createRecordState, openEditorRecord, type EditorModalTarget, type EditorRecordState, type EditorRecordTarget } from './features/save-session/editor-records';
import { Button, Icon, Status, Surface } from '@managerhub/ui';
import { useReducedMotion } from '@managerhub/motion/reduced';
import { readableSaveInspectionError } from './i18n/save-inspection-copy';
import { SaveDecodeProgress } from './features/save-session/SaveDecodeProgress';
import { useDialogFocus } from './useDialogFocus';
import type { NativeSourceSelection } from './features/native-desktop/native-contract';
import type { OpenPlayerDataset } from './usePlayerLibrary';
import './app.css';

const NativeSaveSelection = lazy(() => import('./features/native-desktop/NativeSaveSelection'));
const Overview = lazy(() => import('./features/overview/Overview'));
const NativeCareerOverview = lazy(() => import('./features/overview/NativeCareerOverview'));
const SaveInspector = lazy(() => import('./features/save-library/SaveInspector'));
const Systems = lazy(() => import('./features/systems/Systems'));
const Architecture = lazy(() => import('./features/architecture/Architecture'));
const PlayerWorkspace = lazy(() => import('./PlayerWorkspace').then(module => ({ default: module.PlayerWorkspace })));
const NativeSquadWorkspace = lazy(() => import('./features/native-desktop/NativeSquadWorkspace'));
const SquadWorkspace = lazy(() => import('./SquadWorkspace').then(module => ({ default: module.SquadWorkspace })));
const HistoricalWorkspace = lazy(() => import('./features/historical-snapshots/HistoricalWorkspace'));
const WorkspaceAnimator = lazy(() => import('./WorkspaceAnimator'));
const ActiveSaveToolbar = lazy(() => import('./features/save-session/ActiveSaveToolbar'));
const SaveEntityEditorModal = lazy(() => import('./features/save-session/SaveEntityEditorModal'));

const NAV: { key: WorkspaceKey; title: string; detail: string; icon: 'grid' | 'database' | 'layers' | 'shield' | 'compass' | 'history' }[] = [
  { key: 'overview', title: 'Overview', detail: 'Command center', icon: 'grid' },
  { key: 'saves', title: 'Save Library', detail: 'Local inspection', icon: 'database' },
  { key: 'editor', title: 'Classic Editor', detail: 'Edit decoded records', icon: 'layers' },
  { key: 'players', title: 'Player Lab', detail: 'Exported player scouting', icon: 'compass' },
  { key: 'history', title: 'Historical snapshots', detail: 'FM2013 research captures', icon: 'history' },
  { key: 'squad', title: 'Squad Planner', detail: 'Verified position assignments', icon: 'layers' },
  { key: 'modules', title: 'Football Systems', detail: 'All 27 workstreams', icon: 'layers' },
  { key: 'architecture', title: 'Data & Trust', detail: 'How it works', icon: 'shield' }
];

type OfflineDomainModule = typeof import('@managerhub/domain/fm2013-offline');

interface SaveSessionSource {
  readonly kind: 'save';
  readonly baseDatabase: DecodedSaveDatabase;
  readonly managedClubUid: number | null;
  readonly playerLabClubFilterUid: number | null;
  readonly editorState: EditorTransactionState;
  readonly tools: OfflineDomainModule;
}

type ActiveSource =
  | { readonly kind: 'export'; readonly dataset: PlayerDataset }
  | SaveSessionSource;

interface SaveSession {
  readonly mode: DecodedSaveMode;
  readonly source: ActiveSource | null;
}

function routeFromHash(): WorkspaceKey {
  const hash = window.location.hash.slice(2);
  return NAV.some(n => n.key === hash) ? (hash as WorkspaceKey) : 'overview';
}

function defaultClubUidForSave(db: DecodedSaveDatabase): number | null {
  const humanManaged = db.humans.find(
    human => human.clubUid !== null && db.players.some(player => player.clubUid === human.clubUid)
  );
  return humanManaged?.clubUid ?? null;
}

function buildInspectionFromDecoded(db: DecodedSaveDatabase): SaveInspectionResult {
  return {
    id: db.source.saveId,
    name: db.source.fileName,
    size: db.source.fileSize,
    lastModified: db.source.lastModified,
    signature: db.source.signature,
    sha256: db.source.sha256,
    detectedFamily: db.source.family,
    edition: db.source.edition,
    build: db.source.build,
    support: 'decoded',
    importedAt: db.source.decodedAt,
    inspectionStatus: 'inspected',
    archiveIndex: null,
    warnings: []
  };
}

function WorkspaceLoading() {
  const { t } = useTranslation();
  return <div className="workspace-loading" role="status" aria-live="polite">
    <span className="workspace-loading__spinner" aria-hidden="true"/>
    <span>{t("Loading workspace…")}</span>
  </div>;
}

function Logo({ compact = false }: { compact?: boolean }) {
  const { t } = useTranslation();
  return <div className="logo-row">
    <div className="logo-mark"><div className="logo-mark__inner"><span className="logo-orbit"/></div></div>
    {!compact && <div><strong>MANAGER<span>HUB</span></strong><small>{t("FOOTBALL INTELLIGENCE")}</small></div>}
  </div>;
}

function Rail({ current, onNavigate, onClose }: {
  current: WorkspaceKey; onNavigate: (key: WorkspaceKey) => void; onClose: () => void
}) {
  const { t } = useTranslation();
  return <div className="rail-shell">
    <div className="rail-top"><Logo/><button aria-label={t("Close menu")} className="mobile-close icon-action" onClick={onClose}><Icon name="close"/></button></div>
    <div className="rail-caption">{t("WORKSPACE")}</div>
    <nav className="rail-links" aria-label={t("Main navigation")}>
      {NAV.map(item =>
        <button key={item.key} aria-current={current === item.key ? 'page' : undefined}
          className={'rail-link ' + (current === item.key ? 'rail-link--active' : '')}
          onClick={() => { onNavigate(item.key); onClose(); }}>
          <span className="rail-link__icon"><Icon name={item.icon} size={18}/></span>
          <span className="rail-link__copy"><strong>{t(item.title)}</strong><small>{t(item.detail)}</small></span>
          {current === item.key && <span aria-hidden="true" className="rail-link__active"/>}
        </button>
      )}
    </nav>
    <div className="rail-bottom">
      <div className="rail-project"><span className="rail-project__led"/><div><strong>{t("Local player workspace")}</strong><small>{t("Player Lab · Squad Planner")}</small></div></div>
      <a className="rail-documentation" href="https://github.com/vitoo16/ManagerHub/tree/main/docs" target="_blank" rel="noreferrer">
        <Icon name="book" size={16}/> {t("Project documentation")} <Icon name="arrow" size={15}/>
      </a>
    </div>
  </div>;
}

export default function App({ preferenceStartup }: { preferenceStartup: PreferenceStartup }) {
  const { t } = useTranslation();
  const desktop = isTauri();
  // Only the native selection metadata is held by React. Rust owns all native facts and context.
  const [nativeSelection, setNativeSelection] = useState<NativeSourceSelection | null | undefined>(() => desktop ? undefined : null);
  const sourceGate = useRef({ initialized: !desktop, nativeActive: false, nativeBusy: false, browserResident: false });
  const legacyOpenAllowed = useCallback(() => {
    const gate = sourceGate.current;
    return gate.initialized && !gate.nativeActive && !gate.nativeBusy;
  }, []);
  const onNativeSelectionChange = useCallback((selection: NativeSourceSelection | null | undefined) => {
    sourceGate.current.initialized = selection !== undefined;
    sourceGate.current.nativeActive = !!selection;
    setNativeSelection(selection);
  }, []);
  const [nativeBusy, setNativeBusy] = useState(false);
  const rebuildOriginalRef = useRef<((sha256: string) => void) | null>(null);
  const onNativeBusyChange = useCallback((busy: boolean) => {
    sourceGate.current.nativeBusy = busy;
    setNativeBusy(busy);
  }, []);
  const rebuildOriginal = useCallback((sha256: string) => rebuildOriginalRef.current?.(sha256), []);
  const [view, setView] = useState<WorkspaceKey>(routeFromHash);
  const [visitedViews, setVisitedViews] = useState<ReadonlySet<WorkspaceKey>>(() => new Set([routeFromHash()]));
  const [menuOpen, setMenuOpen] = useState(false);
  const [commandOpen, setCommandOpen] = useState(false);
  const preferences = useAppPreferences(preferenceStartup);
  const { theme, glass, locale } = preferences.value;
  const preferenceChoicePending = preferences.legacy !== null || preferences.copying;
  const [imports, setImports] = useState<SaveInspectionResult[]>([]);
  const [decodedSaves, setDecodedSaves] = useState<Record<string, DecodedSaveDatabase>>({});
  const [rawSaveFiles, setRawSaveFiles] = useState<Record<string, File>>({});
  const [langDbLookup, setLangDbLookup] = useState<Fm2013LangDbLookup | null>(null);
  const [runtimeSigningKey, setRuntimeSigningKey] = useState<Uint8Array | null>(null);
  const [session, setSession] = useState<SaveSession>({ mode: 'realism', source: null });
  const [editorModalTarget, setEditorModalTarget] = useState<EditorModalTarget | null>(null);
  const [editorRecords, setEditorRecords] = useState<EditorRecordState | null>(null);
  const [writingSave, setWritingSave] = useState(false);
  const [writeError, setWriteError] = useState<string | null>(null);
  const [selectedPlayerIdForLab, setSelectedPlayerIdForLab] = useState<string | null>(null);
  const [nativePlayerTarget,setNativePlayerTarget]=useState<{sessionId:string;uid:number}|null>(null);
  const [scoutShortlistIds, setScoutShortlistIds] = useState<string[]>([]);
  const nativeSquadScope = nativeSelection ? nativeSelection.sessionId + ':' + (nativeSelection.context.managedClub?.uid ?? 'all') : null;
  const [nativeSquadState, setNativeSquadState] = useState(() => ({
    scope: nativeSquadScope, plans: createDefaultSquadPlans(), active: 'A' as SquadPlanKey, scenarios:defaultTacticalScenarios(), history:{} as TacticalAdjustmentHistory
  }));
  useEffect(() => {
    setNativeSquadState(previous => previous.scope === nativeSquadScope ? previous :
      {scope:nativeSquadScope, plans:createDefaultSquadPlans(), active:'A', scenarios:defaultTacticalScenarios(),history:{}});
  }, [nativeSquadScope]);
  const [squadPlans, setSquadPlans] = useState<SquadPlans>(createDefaultSquadPlans);
  const [tacticalScenarios, setTacticalScenarios] = useState<TacticalScenarios>(defaultTacticalScenarios);
  const [activeSquadPlan, setActiveSquadPlan] = useState<SquadPlanKey>('A');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [decodeProgress, setDecodeProgress] = useState<FM2013DecodeProgress | null>(null);
  const [decodeNotice, setDecodeNotice] = useState<string | null>(null);
  const inspectionAbortRef = useRef<AbortController | null>(null);
  const inspectionRevisionRef = useRef(0);
  const exportRequestRef = useRef(0);
  const openPendingRef = useRef(false);
  const writePendingRef = useRef(false);
  const langRequestRef = useRef(0);
  const authorizationRequestRef = useRef(0);
  const viewScope = useRef<HTMLElement>(null);
  const commandDialogRef = useRef<HTMLDivElement>(null);
  const reduced = useReducedMotion();

  const legacyResident = session.source !== null || Object.keys(decodedSaves).length > 0 || Object.keys(rawSaveFiles).length > 0;
  useLayoutEffect(() => { sourceGate.current.browserResident = legacyResident; }, [legacyResident]);

  const beforeNativeOpen = useCallback(() => {
    const gate = sourceGate.current;
    return gate.initialized && !gate.nativeBusy && !gate.browserResident && !openPendingRef.current && !writePendingRef.current;
  }, []);

  const saveMode = session.mode;
  const saveSource = session.source?.kind === 'save' ? session.source : null;
  // Depend on the actual projection inputs, not the whole session source.
  // Club filters and navigation must not rebuild the decoded database or the unrelated dataset.
  const nativeDatabase = saveSource?.baseDatabase ?? null;
  const offlineTools = saveSource?.tools ?? null;
  const draftOverlay = saveSource?.editorState.present ?? null;
  const exportedDataset = session.source?.kind === 'export' ? session.source.dataset : null;
  const baseDecodedSave = useMemo(() => {
    if (!nativeDatabase || !offlineTools) return null;
    return langDbLookup
      ? offlineTools.applyLangDbToSaveDatabase(nativeDatabase, langDbLookup)
      : nativeDatabase;
  }, [nativeDatabase, offlineTools, langDbLookup]);

  const activeDecodedSave = useMemo(() => {
    if (!offlineTools || !baseDecodedSave || !draftOverlay) return null;
    return offlineTools.applyDraftOverlayToDatabase(baseDecodedSave, draftOverlay);
  }, [offlineTools, baseDecodedSave, draftOverlay]);

  const activeSaveId = activeDecodedSave?.source.saveId ?? null;
  const managedClubUid = saveSource?.managedClubUid ?? null;
  const playerLabClubFilterUid = saveSource?.playerLabClubFilterUid ?? null;

  const dirtyEntityCount = useMemo(
    () => offlineTools && draftOverlay ? offlineTools.countDirtyEntities(draftOverlay) : 0,
    [offlineTools, draftOverlay]
  );
  const dirtyFieldCount = useMemo(
    () => offlineTools && draftOverlay ? offlineTools.countDirtyFields(draftOverlay) : 0,
    [offlineTools, draftOverlay]
  );

  const squadDataset = useMemo(() => activeDecodedSave && offlineTools
    ? offlineTools.saveDatabaseToPlayerDataset(activeDecodedSave, saveMode, { clubUid: managedClubUid, draft: draftOverlay })
    : exportedDataset,
  [activeDecodedSave, offlineTools, saveMode, managedClubUid, draftOverlay, exportedDataset]);

  const playerLabDataset = useMemo(() => activeDecodedSave && offlineTools
    ? offlineTools.saveDatabaseToPlayerDataset(activeDecodedSave, saveMode, { clubUid: playerLabClubFilterUid, draft: draftOverlay })
    : exportedDataset,
  [activeDecodedSave, offlineTools, saveMode, playerLabClubFilterUid, draftOverlay, exportedDataset]);

  const activeRawSaveFile = activeSaveId ? (rawSaveFiles[activeSaveId] ?? null) : null;
  const effectiveSigningKey = runtimeSigningKey;

  const allDecodedSaveList = useMemo(() => {
    return Object.values(decodedSaves).map(item =>
      activeDecodedSave && item.source.saveId === activeDecodedSave.source.saveId ? activeDecodedSave : item
    );
  }, [decodedSaves, activeDecodedSave]);

  const activateView = useCallback((key: WorkspaceKey) => {
    setVisitedViews(prev => (prev.has(key) ? prev : new Set([...prev, key])));
    setView(key);
  }, []);

  useEffect(() => {
    setTacticalScenarios(previous => {
      const A = tacticalScenarioForFormation(previous.A, squadPlans.A.formation);
      const B = tacticalScenarioForFormation(previous.B, squadPlans.B.formation);
      return A === previous.A && B === previous.B ? previous : { A, B };
    });
  }, [squadPlans.A.formation, squadPlans.B.formation]);

  const resetSquadSessionState = useCallback(() => {
    setSquadPlans(createDefaultSquadPlans());
    setTacticalScenarios(defaultTacticalScenarios());
    setActiveSquadPlan('A');
  }, []);

  const resetPlayerLabSessionState = useCallback(() => {
    setScoutShortlistIds([]);
    setSelectedPlayerIdForLab(null);
  }, []);

  const confirmDiscardIfDirty = useCallback((): boolean => {
    if (dirtyEntityCount === 0) return true;
    return window.confirm(
      t('You have unsaved draft edits on the active save. Discard pending changes and continue?')
    );
  }, [dirtyEntityCount, t]);
  const confirmDiscardRef = useRef(confirmDiscardIfDirty);
  useLayoutEffect(() => { confirmDiscardRef.current = confirmDiscardIfDirty; }, [confirmDiscardIfDirty]);

  const onCancelDecode = useCallback(() => {
    inspectionRevisionRef.current += 1;
    openPendingRef.current = false;
    inspectionAbortRef.current?.abort();
    inspectionAbortRef.current = null;
    setBusy(false);
    setDecodeProgress(null);
  }, []);

  const onPlayerDatasetChange = useCallback<OpenPlayerDataset>(async load => {
    if (!legacyOpenAllowed() || writePendingRef.current || openPendingRef.current) return false;
    const revision = inspectionRevisionRef.current;
    const request = ++exportRequestRef.current;
    const next = load ? await load() : null;
    if (!legacyOpenAllowed() || request !== exportRequestRef.current || revision !== inspectionRevisionRef.current ||
        writePendingRef.current || (load && !next) || next?.source === 'decoded_save' ||
        !confirmDiscardRef.current()) return false;
    onCancelDecode();
    setLangDbLookup(null);
    setRuntimeSigningKey(null);
    setEditorModalTarget(null);
    setEditorRecords(null);
    if (next) sourceGate.current.browserResident = true;
    setSession(current => ({ ...current, source: next ? { kind: 'export', dataset: next } : null }));
    resetSquadSessionState();
    resetPlayerLabSessionState();
    return true;
  }, [legacyOpenAllowed, onCancelDecode, resetSquadSessionState, resetPlayerLabSessionState]);

  const unloadLegacySession = useCallback(() => {
    if (!legacyOpenAllowed() || openPendingRef.current || writePendingRef.current || !confirmDiscardRef.current()) return;
    onCancelDecode();
    exportRequestRef.current += 1;
    langRequestRef.current += 1;
    authorizationRequestRef.current += 1;
    setDecodedSaves({});
    setRawSaveFiles({});
    setLangDbLookup(null);
    setRuntimeSigningKey(null);
    setEditorModalTarget(null);
    setEditorRecords(null);
    setWriteError(null);
    setSession({ mode: 'realism', source: null });
    resetSquadSessionState();
    resetPlayerLabSessionState();
  }, [legacyOpenAllowed, onCancelDecode, resetSquadSessionState, resetPlayerLabSessionState]);

  const loadOfflineTools = useCallback(
    (): Promise<OfflineDomainModule> => import('@managerhub/domain/fm2013-offline'), []
  );

  const commitDecodedSave = useCallback((
    db: DecodedSaveDatabase,
    tools: OfflineDomainModule,
    inspection: SaveInspectionResult,
    rawFile?: File
  ) => {
    sourceGate.current.browserResident = true;
    const initialClubUid = defaultClubUidForSave(db);
    langRequestRef.current += 1;
    authorizationRequestRef.current += 1;
    setLangDbLookup(null);
    setRuntimeSigningKey(null);
    setDecodedSaves(prev => ({ ...prev, [db.source.saveId]: db }));
    if (rawFile) {
      setRawSaveFiles(prev => ({ ...prev, [db.source.saveId]: rawFile }));
    }
    setImports(prev => [inspection, ...prev.filter(item => item.id !== inspection.id)]);
    setSelectedId(inspection.id);
    setEditorModalTarget(null);
    setEditorRecords(null);
    setWriteError(null);
    setSession(current => ({
      ...current,
      source: {
        kind: 'save',
        baseDatabase: db,
        managedClubUid: initialClubUid,
        playerLabClubFilterUid: initialClubUid,
        editorState: tools.createEmptyEditorState(db.source.saveId),
        tools
      }
    }));
    resetSquadSessionState();
    resetPlayerLabSessionState();
  }, [resetSquadSessionState, resetPlayerLabSessionState]);

  const openDecodedSave = useCallback(async (
    saveId: string, read: (saveId: string) => Promise<DecodedSaveDatabase | null>
  ) => {
    if (!legacyOpenAllowed() || writePendingRef.current) return;
    if (saveId === activeSaveId) { onCancelDecode(); return; }
    if (!confirmDiscardIfDirty()) return;
    onCancelDecode();
    const revision = inspectionRevisionRef.current;
    openPendingRef.current = true;
    setBusy(true);
    setEditorModalTarget(null);
    setError(null);
    setDecodeNotice(null);
    try {
      const [db, tools] = await Promise.all([read(saveId), loadOfflineTools()]);
      if (!db || revision !== inspectionRevisionRef.current) return;
      tools.validateDecodedSaveDatabase(db, saveId);
      commitDecodedSave(db, tools, buildInspectionFromDecoded(db));
    } catch (exception) {
      if (revision === inspectionRevisionRef.current) setError(readableSaveInspectionError(exception));
    } finally {
      if (revision === inspectionRevisionRef.current) {
        openPendingRef.current = false;
        setBusy(false);
      }
    }
  }, [activeSaveId, confirmDiscardIfDirty, onCancelDecode, loadOfflineTools, commitDecodedSave, legacyOpenAllowed]);

  const onSwitchDecodedSave = useCallback((saveId: string) => {
    const target = decodedSaves[saveId];
    if (!target) return;
    void openDecodedSave(saveId, () => Promise.resolve(target));
  }, [decodedSaves, openDecodedSave]);

  const onSetSaveMode = useCallback((nextMode: DecodedSaveMode) => {
    if (writePendingRef.current) return;
    if (nextMode === 'realism') {
      authorizationRequestRef.current += 1;
      setRuntimeSigningKey(null);
      setEditorModalTarget(null);
      setEditorRecords(null);
    }
    setSession(current => (current.mode === nextMode ? current : { ...current, mode: nextMode }));
  }, []);

  // Global Managed Club change updates Squad Planner / Tactical Lab ONLY, leaving Player Lab untouched (`AUD-03`).
  const onManagedClubChange = useCallback((nextClubUid: number | null) => {
    if (!saveSource || saveSource.managedClubUid === nextClubUid) return;
    const targetSaveId = saveSource.baseDatabase.source.saveId;
    setSession(current =>
      current.source?.kind === 'save' && current.source.baseDatabase.source.saveId === targetSaveId
        ? { ...current, source: { ...current.source, managedClubUid: nextClubUid } }
        : current
    );
    resetSquadSessionState();
  }, [saveSource, resetSquadSessionState]);

  // Local Player Lab club filter updates Player Lab ONLY, leaving Squad Planner / Tactical Lab untouched (`AUD-03`).
  const onPlayerLabClubFilterChange = useCallback((nextClubUid: number | null) => {
    if (!saveSource || saveSource.playerLabClubFilterUid === nextClubUid) return;
    const targetSaveId = saveSource.baseDatabase.source.saveId;
    setSession(current =>
      current.source?.kind === 'save' && current.source.baseDatabase.source.saveId === targetSaveId
        ? { ...current, source: { ...current.source, playerLabClubFilterUid: nextClubUid } }
        : current
    );
    setScoutShortlistIds([]);
  }, [saveSource]);

  const onCommitEditorOverlay = useCallback((
    label: string,
    mutator: (current: SaveDraftOverlay) => SaveDraftOverlay
  ) => {
    if (openPendingRef.current || writePendingRef.current) return;
    setWriteError(null);
    setSession(current => {
      if (current.source?.kind !== 'save' || current.mode !== 'editor' || !baseDecodedSave ||
          current.source.baseDatabase.source.saveId !== baseDecodedSave.source.saveId) return current;
      try {
        const nextEditorState = current.source.tools.commitEditorTransaction(
          current.source.editorState,
          baseDecodedSave,
          current.mode,
          label,
          mutator
        );
        return {
          ...current,
          source: {
            ...current.source,
            editorState: nextEditorState
          }
        };
      } catch (err) {
        setWriteError(err instanceof Error ? err.message : 'Unable to apply edit.');
        return current;
      }
    });
  }, [baseDecodedSave]);

  const onUndoEdit = useCallback(() => {
    if (openPendingRef.current || writePendingRef.current) return;
    setSession(current => {
      if (current.source?.kind !== 'save' || current.mode !== 'editor') return current;
      return {
        ...current,
        source: {
          ...current.source,
          editorState: current.source.tools.undoEditorTransaction(current.source.editorState)
        }
      };
    });
  }, []);

  const onRedoEdit = useCallback(() => {
    if (openPendingRef.current || writePendingRef.current) return;
    setSession(current => {
      if (current.source?.kind !== 'save' || current.mode !== 'editor') return current;
      return {
        ...current,
        source: {
          ...current.source,
          editorState: current.source.tools.redoEditorTransaction(current.source.editorState)
        }
      };
    });
  }, []);

  const onDiscardAllEdits = useCallback(() => {
    if (openPendingRef.current || writePendingRef.current) return;
    setSession(current => {
      if (current.source?.kind !== 'save' || current.mode !== 'editor') return current;
      return {
        ...current,
        source: {
          ...current.source,
          editorState: current.source.tools.discardEditorTransactions(current.source.editorState)
        }
      };
    });
  }, []);

  const onAttachLangDb = useCallback(async (file: File) => {
    if (!saveSource || openPendingRef.current || writePendingRef.current) return;
    const revision = inspectionRevisionRef.current;
    const request = ++langRequestRef.current;
    const isCurrent = () => revision === inspectionRevisionRef.current && request === langRequestRef.current;
    setError(null);
    try {
      const tools = saveSource?.tools ?? await loadOfflineTools();
      const parsed = await tools.parseFm2013LangDb(file);
      if (isCurrent()) setLangDbLookup(parsed);
    } catch (err) {
      if (isCurrent()) setError(err instanceof Error ? err.message : 'Could not parse lang_db.dat.');
    }
  }, [saveSource, loadOfflineTools]);

  const onAuthorizeFmExe = useCallback(async (file: File) => {
    if (!import.meta.env.DEV || !saveSource || !activeRawSaveFile || saveMode !== 'editor' ||
        !saveSource.tools.isExperimentalWriteProfile(saveSource.baseDatabase.source) || openPendingRef.current || writePendingRef.current) return;
    const revision = inspectionRevisionRef.current;
    const request = ++authorizationRequestRef.current;
    setRuntimeSigningKey(null);
    const isCurrent = () => revision === inspectionRevisionRef.current && request === authorizationRequestRef.current;
    setWriteError(null);
    setError(null);
    try {
      const tools = saveSource.tools;
      const { deriveFm2013SigningKeyFromExecutable } = await import('@managerhub/domain/fm2013-experimental-writer');
      const key = await deriveFm2013SigningKeyFromExecutable(file);
      const container = await tools.parseFm2013Container(activeRawSaveFile);
      const member = await tools.extractFm2013Member(activeRawSaveFile, container, 'game_db.dat');
      if (!member || !await tools.verifyGameDbHmacSha512(member, key)) {
        throw new Error('The selected executable does not authenticate the active save.');
      }
      if (isCurrent()) setRuntimeSigningKey(key);
    } catch (err) {
      if (!isCurrent()) return;
      const msg = err instanceof Error ? err.message : 'Could not authorize FM2013 executable.';
      setWriteError(msg);
      setError(msg);
    }
  }, [saveSource, activeRawSaveFile, saveMode]);

  const onSaveAsFm = useCallback(async (outputFileName: string) => {
    if (!import.meta.env.DEV || saveMode !== 'editor' || openPendingRef.current || writePendingRef.current ||
        !saveSource || !baseDecodedSave || !activeRawSaveFile || !effectiveSigningKey ||
        !saveSource.tools.isExperimentalWriteProfile(saveSource.baseDatabase.source)) return;
    writePendingRef.current = true;
    const revision = inspectionRevisionRef.current;
    setWritingSave(true);
    setWriteError(null);
    let url: string | null = null;
    try {
      const { writePatchedFm2013Save } = await import('@managerhub/domain/fm2013-experimental-writer');
      const result = await writePatchedFm2013Save(
        activeRawSaveFile,
        saveSource.editorState.present,
        {
          signingKey: effectiveSigningKey,
          outputFileName,
          expectedOriginalSha256: baseDecodedSave.source.sha256
        }
      );
      if (revision !== inspectionRevisionRef.current) return;
      const blob = new Blob([new Uint8Array(result.bytes)], { type: 'application/octet-stream' });
      url = URL.createObjectURL(blob);
      const anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = result.fileName;
      anchor.hidden = true;
      document.body.append(anchor);
      try {
        anchor.click();
      } finally {
        anchor.remove();
      }
      setEditorModalTarget(null);
    } catch (err) {
      if (revision === inspectionRevisionRef.current) {
        setWriteError(err instanceof Error ? err.message : 'Failed to write Save As .fm copy.');
      }
    } finally {
      writePendingRef.current = false;
      setWritingSave(false);
      if (url !== null) {
        const pending = url;
        window.setTimeout(() => URL.revokeObjectURL(pending), 30_000);
      }
    }
  }, [saveMode, saveSource, baseDecodedSave, activeRawSaveFile, effectiveSigningKey]);

  useEffect(() => () => {
    inspectionRevisionRef.current += 1;
    inspectionAbortRef.current?.abort();
  }, []);
  useEffect(() => {
    const onHash = () => activateView(routeFromHash());
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, [activateView]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        if (!editorModalTarget) setCommandOpen(open => !open);
      }
      if (event.key === 'Escape') { setCommandOpen(false); setMenuOpen(false); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [editorModalTarget]);
  useDialogFocus(commandDialogRef, commandOpen, '.command-item');

  const navigate = useCallback((key: WorkspaceKey) => {
    const next = '#/' + key;
    if (window.location.hash === next) activateView(key);
    else window.location.hash = next;
    setCommandOpen(false); setMenuOpen(false);
    window.scrollTo({ top: 0, behavior: 'auto' });
  }, [activateView]);
  const openSquad = useCallback(() => navigate('squad'), [navigate]);
  const openPlayers = useCallback(() => navigate('players'), [navigate]);
  const openSaves = useCallback(() => navigate('saves'), [navigate]);

  const onOpenEditorRecord = useCallback((record: EditorRecordTarget) => {
    if (saveMode !== 'editor' || !activeSaveId || openPendingRef.current || writePendingRef.current) return;
    setEditorRecords(current => current ? openEditorRecord(current, record) : createRecordState(record));
  }, [saveMode, activeSaveId]);
  const onCloseEditorRecord = useCallback((record: EditorRecordTarget) => {
    if (saveMode !== 'editor' || openPendingRef.current || writePendingRef.current) return;
    setEditorRecords(current => current ? closeEditorRecord(current, record) : null);
  }, [saveMode]);
  const onQuickEdit = useCallback((record: EditorRecordTarget) => {
    if (saveMode !== 'editor' || !activeSaveId || openPendingRef.current || writePendingRef.current) return;
    if (!canOpenEditorRecord(editorRecords, record)) {
      // Never show another record under the requested edit action when capacity is exhausted.
      setEditorModalTarget(null);
      navigate('editor');
      return;
    }
    onOpenEditorRecord(record);
    setEditorModalTarget(record);
  }, [saveMode, activeSaveId, editorRecords, onOpenEditorRecord, navigate]);
  const onOpenClassicEditor = useCallback(() => {
    if (writePendingRef.current) return;
    setEditorModalTarget(null);
    navigate('editor');
  }, [navigate]);

  const onOpenPlayerFromSave = useCallback((playerUid: number, clubUid: number | null) => {
    if (!activeDecodedSave) return;
    const targetPlayerId = `${activeDecodedSave.source.saveId.slice(0, 12)}:${playerUid}`;
    if (playerLabClubFilterUid !== null && playerLabClubFilterUid !== clubUid) {
      onPlayerLabClubFilterChange(clubUid);
    }
    setSelectedPlayerIdForLab(targetPlayerId);
    navigate('players');
  }, [activeDecodedSave, playerLabClubFilterUid, onPlayerLabClubFilterChange, navigate]);

  const onLoadClubInSquad = useCallback((clubUid: number | null) => {
    onManagedClubChange(clubUid);
    navigate('squad');
  }, [onManagedClubChange, navigate]);

  const onRestoreSaved = useCallback((records: readonly SaveIdentity[]) => {
    setImports(current => {
      const existingIds = new Set(current.map(item => item.id));
      return [...records.filter(item => !existingIds.has(item.id)), ...current];
    });
    setSelectedId(current => current ?? records[0]?.id ?? null);
  }, []);

  const onInspect = useCallback(async (file: File) => {
    if (!legacyOpenAllowed() || writePendingRef.current) return;
    openPendingRef.current = true;
    setEditorModalTarget(null);
    const revision = ++inspectionRevisionRef.current;
    inspectionAbortRef.current?.abort();
    const controller = new AbortController();
    inspectionAbortRef.current = controller;
    setBusy(true);
    setError(null);
    setDecodeNotice(null);
    setDecodeProgress(null);
    try {
      const { decodeSaveInWorker } = await import('./decode-save-in-worker');
      const result = await decodeSaveInWorker(file, {
        signal: controller.signal,
        onProgress: progress => {
          if (!controller.signal.aborted && revision === inspectionRevisionRef.current) {
            setDecodeProgress(progress);
          }
        }
      });
      if (controller.signal.aborted || revision !== inspectionRevisionRef.current) return;
      if (result.database) {
        const tools = await loadOfflineTools();
        if (controller.signal.aborted || revision !== inspectionRevisionRef.current) return;
        if (result.database.source.saveId === activeSaveId && nativeDatabase) {
          if (!activeRawSaveFile && !tools.matchesDecodedWriteSource(nativeDatabase, result.database)) {
            setError('The cached records differ from the original save. Close the cached session in Save Library and reopen the original .fm.');
            return;
          }
          setRawSaveFiles(previous => ({ ...previous, [activeSaveId]: file }));
          setSelectedId(activeSaveId);
        } else {
          if (!confirmDiscardIfDirty()) return;
          commitDecodedSave(result.database, tools, result.inspection, file);
        }
      } else {
        setImports(previous => previous.some(item => item.id === result.inspection.id && item.support === 'decoded')
          ? previous
          : [result.inspection, ...previous.filter(item => item.id !== result.inspection.id)]);
        setSelectedId(result.inspection.id);
      }
      setDecodeNotice(result.database ? null : result.decodeNotice ?? 'No supported FM2013 database was activated. The previous active session is unchanged.');
    } catch (exception) {
      if (!controller.signal.aborted && revision === inspectionRevisionRef.current) {
        setError(readableSaveInspectionError(exception));
      }
    } finally {
      if (revision === inspectionRevisionRef.current) {
        openPendingRef.current = false;
        inspectionAbortRef.current = null;
        setBusy(false);
        setDecodeProgress(null);
      }
    }
  }, [activeSaveId, nativeDatabase, activeRawSaveFile, confirmDiscardIfDirty, loadOfflineTools, commitDecodedSave, legacyOpenAllowed]);

  const remove = useCallback((id: string) => {
    if (writePendingRef.current) return;
    if (activeSaveId === id && !confirmDiscardIfDirty()) return;
    setImports(prev => prev.filter(file => file.id !== id));
    setSelectedId(current => current === id ? null : current);
    setDecodedSaves(prev => {
      if (!(id in prev)) return prev;
      const copy = { ...prev };
      delete copy[id];
      return copy;
    });
    setRawSaveFiles(prev => {
      if (!(id in prev)) return prev;
      const copy = { ...prev };
      delete copy[id];
      return copy;
    });
    if (activeSaveId === id) {
      onCancelDecode();
      setLangDbLookup(null);
      setRuntimeSigningKey(null);
      setEditorModalTarget(null);
      setEditorRecords(null);
      setSession(current =>
        current.source?.kind === 'save' && current.source.baseDatabase.source.saveId === id
          ? { ...current, source: null }
          : current
      );
      resetSquadSessionState();
      resetPlayerLabSessionState();
    }
  }, [activeSaveId, confirmDiscardIfDirty, onCancelDecode, resetSquadSessionState, resetPlayerLabSessionState]);

  const editorProps = baseDecodedSave && activeDecodedSave && saveSource ? {
    baseDatabase: baseDecodedSave,
    workingDatabase: activeDecodedSave,
    overlay: saveSource.editorState.present,
    managedClubUid,
    hasRawSaveBytes: activeRawSaveFile !== null,
    writerKeyReady: effectiveSigningKey !== null,
    writingSave,
    writeError,
    dirtyFieldCount,
    recordState: editorRecords,
    onOpenRecord: onOpenEditorRecord,
    onCloseRecord: onCloseEditorRecord,
    onClose: () => { if (!writePendingRef.current) setEditorModalTarget(null); },
    onCommitOverlay: onCommitEditorOverlay,
    onDiscardAll: onDiscardAllEdits,
    onAuthorizeFmExe: (file: File) => void onAuthorizeFmExe(file),
    onSaveAsFm: (fileName: string) => void onSaveAsFm(fileName)
  } : null;

  const selected = imports.find(f => f.id === selectedId) ?? imports[0] ?? null;
  const activeItem = NAV.find(n => n.key === view) ?? NAV[0];

  return <div className="app-frame">
    <a className="skip-link" href="#main-content" onClick={event => {
      event.preventDefault();
      viewScope.current?.focus();
      viewScope.current?.scrollIntoView({ block: 'start' });
    }}>{t('Skip to main content')}</a>
    {menuOpen && <button className="mobile-backdrop" aria-label={t("Close navigation menu")} onClick={() => setMenuOpen(false)}/>}
    <aside className={'sidebar mh-surface mh-surface--glass ' + (menuOpen ? 'sidebar--open' : '')} aria-label={t("Primary sidebar")}><Rail current={view} onNavigate={navigate} onClose={() => setMenuOpen(false)}/></aside>
    <div className="app-column">
      <header className="topbar mh-surface mh-surface--glass">
        <div className="topbar-left"><button aria-label={t("Open navigation menu")} className="icon-action mobile-menu" onClick={() => setMenuOpen(true)}><Icon name="menu"/></button>
          <div className="topbar-breadcrumb"><span>{t("ManagerHub")}</span><Icon name="chevron" size={14}/><strong>{t(activeItem?.title ?? 'Overview')}</strong></div>
        </div>
        <div className="topbar-right">
          <button className="command-trigger" disabled={editorModalTarget !== null} onClick={() => setCommandOpen(true)}>
            <Icon name="search" size={15}/><span>{t("Quick navigate")}</span>
          </button>
          <div className="language-switch" role="group" aria-label={t('Change language')}>
            <button type="button" lang="vi" aria-pressed={locale === 'vi'} disabled={preferenceChoicePending}
              onClick={() => preferences.update({ locale: 'vi' })}>VI<span className="visually-hidden"> {t('Switch language to Vietnamese')}</span></button>
            <button type="button" lang="en" aria-pressed={locale === 'en'} disabled={preferenceChoicePending}
              onClick={() => preferences.update({ locale: 'en' })}>EN<span className="visually-hidden"> {t('Switch language to English')}</span></button>
          </div>
          <button className="icon-action" aria-label={t(theme === 'dark' ? 'Switch to light mode' : 'Switch to dark mode')} disabled={preferenceChoicePending} onClick={() => preferences.update({ theme: theme === 'dark' ? 'light' : 'dark' })}><Icon name={theme === 'dark' ? 'sun' : 'moon'} size={18}/></button>
          <button className="icon-action" aria-label={t(glass === 'on' ? 'Disable glass effects' : 'Enable glass effects')} title={t(glass === 'on' ? 'Disable glass' : 'Enable glass')} disabled={preferenceChoicePending} onClick={() => preferences.update({ glass: glass === 'on' ? 'off' : 'on' })}><Icon name="settings" size={18}/></button>
          <div className="topbar-divider"/>
          <Status tone="positive">{t("Local first")}</Status>
        </div>
      </header>

      {preferences.legacy && (
        <section className="preference-notice mh-surface" aria-label={t('Previous appearance preferences')}>
          <div>
            <strong>{t('Previous appearance preferences')}</strong>
            <p>{t('Copy the previous browser appearance settings to this device, or keep defaults. Your previous browser settings will not be changed.')}</p>
            <p>{t('Theme: {{theme}} · Glass: {{glass}} · Language: {{locale}}', {
              theme: t(preferences.legacy.theme === 'dark' ? 'Dark' : 'Light'),
              glass: t(preferences.legacy.glass === 'on' ? 'On' : 'Off'),
              locale: preferences.legacy.locale === 'vi' ? 'Tiếng Việt' : 'English'
            })}</p>
          </div>
          <div className="preference-actions">
            <Button disabled={preferences.copying} onClick={() => preferences.resolveLegacy(true)}>{t('Copy previous preferences')}</Button>
            <Button disabled={preferences.copying} onClick={() => preferences.resolveLegacy(false)}>{t('Keep defaults')}</Button>
          </div>
        </section>
      )}
      {preferences.failed && (
        <div className="preference-notice mh-surface" role="status">
          {t('Device preferences could not be loaded or saved. Appearance changes apply only for this session. Reopen ManagerHub to load device settings again.')}
        </div>
      )}

      {activeDecodedSave && (
        <Suspense fallback={null}>
          <ActiveSaveToolbar
            database={activeDecodedSave}
            allDecodedSaves={allDecodedSaveList}
            saveMode={saveMode}
            managedClubUid={managedClubUid}
            dirtyEntityCount={dirtyEntityCount}
            dirtyFieldCount={dirtyFieldCount}
            canUndo={(saveSource?.editorState.past.length ?? 0) > 0}
            canRedo={(saveSource?.editorState.future.length ?? 0) > 0}
            hasRawSaveBytes={activeRawSaveFile !== null}
            writerKeyReady={effectiveSigningKey !== null}
            busy={busy || writingSave}
            onOpenSaveFile={file => void onInspect(file)}
            onSwitchSave={onSwitchDecodedSave}
            onSetSaveMode={onSetSaveMode}
            onManagedClubChange={onManagedClubChange}
            onAttachLangDb={file => void onAttachLangDb(file)}
            onAuthorizeFmExe={file => void onAuthorizeFmExe(file)}
            onUndo={onUndoEdit}
            onRedo={onRedoEdit}
            onOpenMassEditModal={() => setEditorModalTarget({ kind: 'mass_edit' })}
            onOpenSaveAsModal={() => setEditorModalTarget({ kind: 'save_as' })}
          />
        </Suspense>
      )}

      <main ref={viewScope} className="main-area" id="main-content" tabIndex={-1}>
        {desktop && <div data-animate={nativeSelection && (view === 'saves' || view === 'editor' || view === 'players') ? 'workspace' : undefined}>
          {nativeSelection && (view === 'saves' || view === 'editor' || view === 'players') && <div className="page-title">
            <h1>{t(view === 'saves' ? 'Save Library' : view === 'players' ? 'Player Lab' : 'Classic Editor')}</h1>
            {view === 'players' && <p>{t('Native browsing, role analysis, player development and recruitment are available.')}</p>}
            {view === 'editor' && <p>{t('Use the shared native browser to stage Editor drafts. Native writing is disabled.')}</p>}
          </div>}
          <Suspense fallback={<WorkspaceLoading/>}><NativeSaveSelection
            selected={nativeSelection} onChange={onNativeSelectionChange} onBusyChange={onNativeBusyChange} beforeOpen={beforeNativeOpen} rebuildRef={rebuildOriginalRef}
            legacyResident={legacyResident} legacyBusy={busy || writingSave} onUnloadLegacy={unloadLegacySession}
            browse={view === 'saves' || view === 'editor' || view === 'players'} playersOnly={view === 'players'}
            initialPlayerUid={nativePlayerTarget?.sessionId===nativeSelection?.sessionId?nativePlayerTarget?.uid:undefined} onBrowse={openSaves} onOpenSquad={openSquad}/></Suspense>
        </div>}
        {view !== 'saves' && busy && <SaveDecodeProgress progress={decodeProgress} onCancel={onCancelDecode}/>}
        {view !== 'saves' && (error || decodeNotice) && (
          <div role="alert" className="inline-alert"><Icon name="warning" size={18}/><span>{error ? t(error) : decodeNotice ? t(decodeNotice) : null}</span></div>
        )}
        <Suspense fallback={null}><WorkspaceAnimator scope={viewScope} view={`${view}:${nativeSelection === undefined ? "pending" : nativeSelection?.sessionId ?? "browser"}`} reduced={reduced}/></Suspense>
        {nativeSelection && view === 'overview' && <div data-animate="workspace"><Suspense fallback={<WorkspaceLoading/>}>
          <NativeCareerOverview selection={nativeSelection} go={navigate}/>
        </Suspense></div>}
        {visitedViews.has('overview') && nativeSelection === null && (
          <div hidden={view !== 'overview'} data-animate={view === 'overview' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <Overview
                imports={imports}
                current={squadDataset}
                activeDecodedSave={activeDecodedSave}
                onDataset={onPlayerDatasetChange}
                go={navigate}
              />
            </Suspense>
          </div>
        )}
        {visitedViews.has('players') && !nativeSelection && (
          <div hidden={view !== 'players'} data-animate={view === 'players' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <PlayerWorkspace
                dataset={playerLabDataset}
                shortlistIds={scoutShortlistIds}
                setShortlistIds={setScoutShortlistIds}
                onDataset={onPlayerDatasetChange}
                onOpenSquad={openSquad}
                activeDecodedSave={activeDecodedSave}
                saveMode={saveMode}
                onSetSaveMode={onSetSaveMode}
                clubFilterUid={playerLabClubFilterUid}
                onClubFilterChange={onPlayerLabClubFilterChange}
                initialPlayerId={selectedPlayerIdForLab}
                onEditPlayer={saveMode === 'editor' && !busy && !writingSave ? uid => onQuickEdit({ kind: 'player', uid }) : undefined}
              />
            </Suspense>
          </div>
        )}
        {visitedViews.has('history') && (!nativeSelection || view === 'history') && (
          <div hidden={view !== 'history'} data-animate={view === 'history' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <HistoricalWorkspace/>
            </Suspense>
          </div>
        )}
        {nativeSelection && view === 'squad' && nativeSquadState.scope === nativeSquadScope &&
          <div data-animate="workspace">
            <Suspense fallback={<WorkspaceLoading/>}>
              <NativeSquadWorkspace key={nativeSquadScope} selected={nativeSelection}
                onOpenPlayer={uid=>{setNativePlayerTarget({sessionId:nativeSelection.sessionId,uid});navigate('players');}}
                plans={nativeSquadState.plans} active={nativeSquadState.active} scenarios={nativeSquadState.scenarios} history={nativeSquadState.history}
                setScenarios={change => setNativeSquadState(previous => previous.scope !== nativeSquadScope ? previous :
                  {...previous,scenarios:typeof change === 'function' ? change(previous.scenarios) : change})}
                setHistory={change => setNativeSquadState(previous => previous.scope !== nativeSquadScope ? previous :
                  {...previous,history:typeof change === 'function' ? change(previous.history) : change})}
                setPlans={change => setNativeSquadState(previous => {
                    if (previous.scope !== nativeSquadScope) return previous;
                    const plans = typeof change === 'function' ? change(previous.plans) : change;
                    return {...previous,plans,scenarios:{
                      A:tacticalScenarioForFormation(previous.scenarios.A,plans.A.formation),
                      B:tacticalScenarioForFormation(previous.scenarios.B,plans.B.formation)
                    }};
                  })}
                setActive={change => setNativeSquadState(previous => previous.scope !== nativeSquadScope ? previous :
                  {...previous,active:typeof change === 'function' ? change(previous.active) : change})}/>
            </Suspense>
          </div>}
        {visitedViews.has('squad') && !nativeSelection && (
          <div hidden={view !== 'squad'} data-animate={view === 'squad' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <SquadWorkspace
                dataset={squadDataset}
                onImport={openPlayers}
                onOpenSaves={openSaves}
                onDataset={onPlayerDatasetChange}
                plans={squadPlans}
                setPlans={setSquadPlans}
                active={activeSquadPlan}
                setActive={setActiveSquadPlan}
                tacticalScenarios={tacticalScenarios}
                setTacticalScenarios={setTacticalScenarios}
                activeDecodedSave={activeDecodedSave}
                clubFilterUid={managedClubUid}
                onClubFilterChange={onManagedClubChange}
                onOpenPlayer={uid => onOpenPlayerFromSave(uid, managedClubUid)}
              />
            </Suspense>
          </div>
        )}
        {visitedViews.has('saves') && !nativeSelection && (
          <div hidden={view !== 'saves'} data-animate={view === 'saves' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <SaveInspector
                imports={imports}
                selected={selected}
                onInspect={onInspect}
                onRemove={remove}
                busy={busy}
                error={error}
                select={setSelectedId}
                onRestoreSaved={onRestoreSaved}
                decodeProgress={decodeProgress}
                onCancelDecode={onCancelDecode}
                decodeNotice={decodeNotice}
                decodedSaves={decodedSaves}
                activeDecodedSave={activeDecodedSave}
                draft={saveMode === 'editor' ? draftOverlay : null}
                saveMode={saveMode}
                onSetSaveMode={onSetSaveMode}
                onOpenDecodedSave={openDecodedSave}
                onRebuildOriginal={desktop ? rebuildOriginal : undefined}
                rebuildDisabled={nativeSelection !== null || nativeBusy || legacyResident || busy || writingSave}
                onSwitchDecodedSave={onSwitchDecodedSave}
                onOpenPlayerFromSave={onOpenPlayerFromSave}
                onLoadClubInSquad={onLoadClubInSquad}
                onEditEntity={saveMode === 'editor' && !busy && !writingSave ? onQuickEdit : undefined}
                onOpenSaveAsModal={saveMode === 'editor' && !busy && !writingSave ? () => setEditorModalTarget({ kind: 'save_as' }) : undefined}
              />
            </Suspense>
          </div>
        )}
        {view === 'editor' && !nativeSelection && <div className="view-flow" data-animate="workspace">
          <div className="page-title">
            <h1>{t('Classic Editor')}</h1>
            <p>{t('Edit records from the active save without leaving your other workspaces.')}</p>
          </div>
          {!editorProps ? <Surface className="editor-workspace-empty">
            <p>{t('Open a decoded FM2013 save in Save Library to use Classic Editor.')}</p>
            <Button onClick={openSaves}>{t('Save Library')}</Button>
          </Surface> : saveMode !== 'editor' ? <Surface className="editor-workspace-empty">
            <p>{t('Classic Editor is unavailable in Realism mode. Enable Editor mode to edit native records.')}</p>
            <Button disabled={busy || writingSave} onClick={() => onSetSaveMode('editor')}>{t('Enable Editor mode')}</Button>
          </Surface> : (busy || writingSave) ? <p role="status">{t('Loading workspace…')}</p> : !editorModalTarget && (
            <Suspense fallback={<WorkspaceLoading/>}>
              <SaveEntityEditorModal key={baseDecodedSave?.source.saveId} {...editorProps} target={{ kind: 'browse' }} embedded/>
            </Suspense>
          )}
        </div>}
        {visitedViews.has('modules') && (!nativeSelection || view === 'modules') && (
          <div hidden={view !== 'modules'} data-animate={view === 'modules' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <Systems/>
            </Suspense>
          </div>
        )}
        {visitedViews.has('architecture') && (!nativeSelection || view === 'architecture') && (
          <div hidden={view !== 'architecture'} data-animate={view === 'architecture' ? 'workspace' : undefined}>
            <Suspense fallback={<WorkspaceLoading/>}>
              <Architecture preferences={preferences}/>
            </Suspense>
          </div>
        )}
        <footer className="app-footer"><span>{t("MANAGERHUB  /  DEVELOPMENT WORKSPACE")}</span><span>{t(nativeSelection ? 'Source file unchanged. Native writing is disabled.' : 'Read-only browser inspection · No source save changes')}</span></footer>
      </main>
    </div>

    {editorModalTarget && !busy && saveMode === 'editor' && editorProps && (
      <Suspense fallback={null}>
        <SaveEntityEditorModal
          key={`${editorProps.baseDatabase.source.saveId}:${editorModalTarget.kind}:${'uid' in editorModalTarget ? editorModalTarget.uid : ''}`}
          target={editorModalTarget}
          {...editorProps}
          onOpenWorkspace={onOpenClassicEditor}
        />
      </Suspense>
    )}

    {commandOpen && <div className="command-overlay" role="presentation" onMouseDown={event => {if(event.target === event.currentTarget) setCommandOpen(false);}}>
      <div ref={commandDialogRef} className="command-dialog mh-surface mh-surface--glass" role="dialog" tabIndex={-1} aria-modal="true" aria-label={t("Quick navigation")}>
        <div className="command-top"><Icon name="search" size={19}/><span>{t("Jump to a workspace")}</span><button className="icon-action" onClick={() => setCommandOpen(false)} aria-label={t("Close quick navigation")}><Icon name="close" size={17}/></button></div>
        {NAV.map(item => <button key={item.key} className="command-item" onClick={() => navigate(item.key)}><Icon name={item.icon}/><span>{t(item.title)}</span><Icon name="arrow" size={15}/></button>)}
        <div className="command-footer">{t("Esc to close · Ctrl/⌘ K to open")}</div>
      </div>
    </div>}
  </div>;
}
