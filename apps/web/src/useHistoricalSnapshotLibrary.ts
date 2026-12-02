import { isTauri } from '@tauri-apps/api/core';
import { useNativeHistoricalSnapshotLibrary } from './features/native-desktop/native-historical-library';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  HistoricalSnapshotMode, HistoricalSnapshotRecord, HistoricalSnapshotSummary
} from '@managerhub/domain';
import type { HistoricalArchive, HistoricalArchiveDescriptor } from '@managerhub/domain/historical-archive';
import { announceHistoricalLibraryCommit, onHistoricalLibraryCommit } from './historical-library-sync';
import {
  clearHistoricalSnapshotLibrary, deleteHistoricalSnapshot, getHistoricalSnapshot,
  listHistoricalSnapshotSummaries, saveEditorHistoricalSnapshotPair, saveRealismHistoricalSnapshot,
  readSavedHistoricalArchive, checkSavedHistoricalArchiveCompanion, importSavedHistoricalArchive,
  type HistoricalSnapshotSaveResult
} from '@managerhub/storage/historical-live-snapshots';

type Activity = 'opening' | 'saving' | 'deleting' | 'clearing' | 'importing' | null;

function useBrowserHistoricalSnapshotLibrary(mode: HistoricalSnapshotMode, enabled:boolean) {
  const [items, setItems] = useState<HistoricalSnapshotSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadedMode, setLoadedMode] = useState<HistoricalSnapshotMode | null>(null);
  const [activity, setActivity] = useState<Activity>(null);
  const pending=useRef(false);
  const currentMode=useRef(mode);
  currentMode.current=mode;
  const [error, setError] = useState<string | null>(null);
  const [canClearIncompatible, setCanClearIncompatible] = useState(false);
  const [externalRevision, setExternalRevision] = useState(0);
  const [syncedExternalRevision, setSyncedExternalRevision] = useState(0);

  useEffect(() => enabled ? onHistoricalLibraryCommit(() => setExternalRevision(value => value + 1)) : undefined, [enabled]);

  const reload = useCallback(async () => {
    const rows = await listHistoricalSnapshotSummaries(mode);
    setItems(rows);
    setLoadedMode(mode);
  }, [mode]);

  useEffect(() => {
    if (!enabled) return;
    let active = true;
    setLoading(true);
    setLoadedMode(null);
    setError(null);
    setCanClearIncompatible(false);
    listHistoricalSnapshotSummaries(mode).then(rows => {
      if (active) {
        setItems(rows);
        setLoadedMode(mode);
        setSyncedExternalRevision(externalRevision);
      }
    }).catch(cause => {
      if (active) {
        setError(message(cause));
        setCanClearIncompatible(cause instanceof Error && /incompatible|schema validation|damaged/u.test(cause.message));
        setLoadedMode(mode);
        setSyncedExternalRevision(externalRevision);
      }
    }).finally(() => {
      if (active) setLoading(false);
    });
    return () => { active = false; };
  }, [mode, externalRevision, enabled]);

  const save = useCallback(async (
    record: HistoricalSnapshotRecord, pairedRecord: HistoricalSnapshotRecord | null
  ): Promise<HistoricalSnapshotSaveResult | null> => {
    if (pending.current) return null;
    pending.current=true;
    setActivity('saving');
    setError(null);
    setCanClearIncompatible(false);
    try {
      const result = record.mode === 'editor'
        ? pairedRecord
          ? await saveEditorHistoricalSnapshotPair(record, pairedRecord)
          : (() => { throw new Error('The separately redacted Realism projection is missing. Reimport this capture before saving.'); })()
        : await saveRealismHistoricalSnapshot(record);
      if (result.status !== 'duplicate') announceHistoricalLibraryCommit();
      try { await reload(); } catch (cause) { setError(message(cause)); }
      return result;
    } catch (cause) {
      setError(message(cause));
      setCanClearIncompatible(cause instanceof Error && /incompatible with this version/u.test(cause.message));
      return null;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, [reload]);

  const open = useCallback(async (id: string): Promise<HistoricalSnapshotRecord | null> => {
    if (pending.current) return null;
    pending.current=true;
    setActivity('opening');
    setError(null);
    try {
      return await getHistoricalSnapshot(id, mode);
    } catch (cause) {
      setError(message(cause));
      setCanClearIncompatible(cause instanceof Error && /incompatible with this version/u.test(cause.message));
      return null;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, [mode]);

  const remove = useCallback(async (id: string): Promise<boolean> => {
    if (pending.current) return false;
    pending.current=true;
    setActivity('deleting');
    setError(null);
    try {
      await deleteHistoricalSnapshot(id);
      announceHistoricalLibraryCommit();
      try { await reload(); } catch (cause) { setError(message(cause)); }
      return true;
    } catch (cause) {
      setError(message(cause));
      return false;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, [reload]);

  const clearIncompatible = useCallback(async (): Promise<boolean> => {
    if (pending.current) return false;
    pending.current=true;
    setActivity('clearing');
    setError(null);
    setCanClearIncompatible(false);
    try {
      await clearHistoricalSnapshotLibrary();
      announceHistoricalLibraryCommit();
      await reload();
      return true;
    } catch (cause) {
      setError(message(cause));
      setCanClearIncompatible(true);
      return false;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, [reload]);

  const readArchive=useCallback(async(id:string):Promise<HistoricalArchive|null>=>{
    const summary=loadedMode===mode?items.find(row=>row.id===id):undefined;
    if (!summary || pending.current || loading) return null;
    pending.current=true;setActivity('opening');setError(null);
    try {return await readSavedHistoricalArchive(summary);}
    catch(cause){setError(message(cause));return null;}
    finally {pending.current=false;setActivity(null);}
  },[mode,items,loadedMode,loading]);
  const checkArchiveCompanion=useCallback(async(archive:HistoricalArchiveDescriptor):Promise<boolean>=>{
    if (archive.summary.mode!==mode || pending.current || loading || loadedMode!==mode) return false;
    pending.current=true;setActivity('opening');setError(null);
    try {return await checkSavedHistoricalArchiveCompanion(archive);}
    catch(cause){setError(message(cause));return false;}
    finally {pending.current=false;setActivity(null);}
  },[mode,loadedMode,loading]);
  const importArchive=useCallback(async(archive:HistoricalArchive,baseline:readonly HistoricalSnapshotSummary[]):Promise<boolean>=>{
    if (archive.summary.mode!==mode || currentMode.current!==mode || pending.current || loading || loadedMode!==mode) return false;
    pending.current=true;setActivity('importing');setError(null);setCanClearIncompatible(false);
    try {
      await importSavedHistoricalArchive(archive,baseline);
      announceHistoricalLibraryCommit();
      await reload();
      return true;
    } catch(cause){
      setError(message(cause));
      try {await reload();} catch(readError){setError(message(readError));}
      return false;
    } finally {pending.current=false;setActivity(null);}
  },[mode,loadedMode,loading,reload]);
  const clearError = useCallback(() => {
    setError(null);
    setCanClearIncompatible(false);
  }, []);

  return useMemo(() => ({
    desktop:false, ready:loadedMode===mode && !loading, legacy:null, migrationPending:[] as HistoricalSnapshotSummary[],
    migrate:async (_copy:boolean)=>false, retry:clearError,
    items: loadedMode === mode ? items : [],
    loading: loading || loadedMode !== mode,
    activity,
    error: loadedMode === mode ? error : null,
    canClearIncompatible: loadedMode === mode && canClearIncompatible,
    syncedExternalRevision: loadedMode === mode && !loading ? syncedExternalRevision : null,
    reload, save, open, remove, clearIncompatible, clearError, readArchive, checkArchiveCompanion, importArchive
  }), [items, loading, loadedMode, mode, activity, error, canClearIncompatible, syncedExternalRevision, reload, save, open, remove, clearIncompatible, clearError, readArchive, checkArchiveCompanion, importArchive]);
}

export function useHistoricalSnapshotLibrary(mode: HistoricalSnapshotMode) {
  const desktop=isTauri();
  const native=useNativeHistoricalSnapshotLibrary(mode,desktop);
  const browser=useBrowserHistoricalSnapshotLibrary(mode,!desktop);
  return desktop?native:browser;
}

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : 'The browser could not access the historical snapshot library.';
}
