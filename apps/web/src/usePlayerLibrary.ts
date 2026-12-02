import { isTauri } from '@tauri-apps/api/core';
import { useNativePlayerLibrary, type PlayerLibraryActivity } from './features/native-desktop/native-player-library';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { PlayerDataset, SavedPlayerExportSummary } from '@managerhub/domain';
import type { PortablePlayerRecord } from '@managerhub/domain/player-archive';
import {
  deleteSavedPlayerExport, getSavedPlayerExport, importSavedPlayerArchive, readSavedPlayerArchive,
  listSavedPlayerExports, savePlayerExport
} from '@managerhub/storage';

export type OpenPlayerDataset = (
  load: (() => Promise<PlayerDataset | null>) | null
) => Promise<boolean>;

type Activity = PlayerLibraryActivity;

/** IndexedDB is opt-in: importing a player file never persists anything automatically. */
function useBrowserPlayerLibrary(enabled:boolean) {
  const [items, setItems] = useState<SavedPlayerExportSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [activity, setActivity] = useState<Activity>(null);
  const pending=useRef(false);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    const results = await listSavedPlayerExports();
    setItems(results);
  }, []);

  useEffect(() => {
    if (!enabled) return;
    let active = true;
    listSavedPlayerExports().then(results => {
      if (active) setItems(results);
    }).catch(cause => {
      if (active) setError(message(cause));
    }).finally(() => {
      if (active) setLoading(false);
    });
    return () => { active = false; };
  }, [enabled]);

  const save = useCallback(async (dataset: PlayerDataset): Promise<boolean> => {
    if (pending.current) return false;
    pending.current=true;
    setActivity('saving');
    setError(null);
    try {
      await savePlayerExport(dataset);
      await reload();
      return true;
    } catch (cause) {
      setError(message(cause));
      return false;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, [reload]);

  const open = useCallback(async (id: string): Promise<PlayerDataset | null> => {
    if (pending.current) return null;
    pending.current=true;
    setActivity('opening');
    setError(null);
    try {
      return (await getSavedPlayerExport(id)).dataset;
    } catch (cause) {
      setError(message(cause));
      return null;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, []);

  const remove = useCallback(async (id: string): Promise<boolean> => {
    if (pending.current) return false;
    pending.current=true;
    setActivity('deleting');
    setError(null);
    try {
      await deleteSavedPlayerExport(id);
      await reload();
      return true;
    } catch (cause) {
      setError(message(cause));
      return false;
    } finally {
      pending.current=false;
      setActivity(null);
    }
  }, [reload]);

  const readArchive = useCallback(async (id:string):Promise<PortablePlayerRecord|null> => {
    const expected=items.find(row=>row.id===id);
    if (!expected || pending.current) return null;
    pending.current=true;
    setActivity('opening');
    setError(null);
    try {return await readSavedPlayerArchive(id,expected);}
    catch(cause){setError(message(cause));return null;}
    finally {pending.current=false;setActivity(null);}
  },[items]);

  const importArchive = useCallback(async (archive:PortablePlayerRecord,baseline:readonly SavedPlayerExportSummary[]):Promise<boolean> => {
    if (pending.current || loading) return false;
    pending.current=true;
    setActivity('importing');
    setError(null);
    try {await importSavedPlayerArchive(archive,baseline);await reload();return true;}
    catch(cause){
      setError(message(cause));
      // Refresh the authoritative summary catalogue after a rejected/stale operation.
      try {await reload();} catch(readError){setError(message(readError));}
      return false;
    }
    finally {pending.current=false;setActivity(null);}
  },[loading,reload]);

  const clearError = useCallback(() => setError(null), []);

  return useMemo(() => ({
    items, loading, activity, error, clearError, save, open, remove, readArchive, importArchive,
    desktop:false, ready:!loading, legacy:null, migrationPending:[] as SavedPlayerExportSummary[],
    migrate:async (_copy:boolean)=>false, retry:clearError
  }), [items, loading, activity, error, clearError, save, open, remove, readArchive, importArchive]);
}

export function usePlayerLibrary() {
  const desktop=isTauri();
  const native=useNativePlayerLibrary(desktop);
  const browser=useBrowserPlayerLibrary(!desktop);
  return desktop?native:browser;
}

function message(cause: unknown): string {
  return cause instanceof Error ? cause.message : 'The browser could not access its local library.';
}
