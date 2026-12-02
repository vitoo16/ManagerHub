import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { importNativeInspectionArchive, loadNativeInspections, migrateNativeInspections, removeNativeInspection, saveNativeInspection, type InspectionSnapshot } from './features/native-desktop/native-inspection-library';
import type { InspectionArchivePreview } from '@managerhub/domain/inspection-archive';
import type { SaveIdentity } from '@managerhub/domain';
import type { SaveInspectionResult } from '@managerhub/domain/save-library';
import {
  clearSavedSaveInspectionMetadata, deleteSavedSaveInspectionMetadata,
  importSavedInspectionArchive, listSavedSaveInspections, saveSaveInspectionMetadata
} from '@managerhub/storage/save-inspections';

type Activity = 'saving' | 'deleting' | 'migrating' | 'importing' | null;

/** Save metadata is persisted only after an explicit user action; the .fm bytes are never stored. */
export function useSaveInspectionLibrary() {
  const desktop = isTauri();
  const [ready, setReady] = useState(false);
  const [legacy, setLegacy] = useState<SaveIdentity[] | null>(null);
  const [attempt, setAttempt] = useState(0);
  const nativeToken = useRef<string | null>(null);
  const pending = useRef(false);
  const [items, setItems] = useState<SaveIdentity[]>([]);
  const [loading, setLoading] = useState(true);
  const [activity, setActivity] = useState<Activity>(null);
  const [error, setError] = useState<string | null>(null);
  const [canClearIncompatible, setCanClearIncompatible] = useState(false);

  const reload = useCallback(async () => {
    const records = await listSavedSaveInspections();
    setItems(records);
  }, []);

  const acceptNative = useCallback((snapshot: InspectionSnapshot) => {
    nativeToken.current = snapshot.token;
    setItems(snapshot.records);
    setLegacy(null);
  }, []);

  useEffect(() => {
    let active = true;
    const load = async () => {
      if (desktop) {
        const result = await loadNativeInspections();
        if (!active) return;
        nativeToken.current = result.snapshot?.token ?? null;
        setItems(result.snapshot?.records ?? []);
        setLegacy(result.legacy);
      } else {
        const records = await listSavedSaveInspections();
        if (!active) return;
        setItems(records);
      }
      setReady(true);
    };
    void load().catch(cause => {
      if (active) {
        setError(desktop ? nativeError(cause) : toSaveLibraryError(cause));
        setCanClearIncompatible(!desktop && isIncompatibleMetadataError(cause));
      }
    }).finally(() => {
      if (active) setLoading(false);
    });
    return () => { active = false; };
  }, [desktop, attempt]);

  const retry = useCallback(() => {
    if (pending.current) return;
    setReady(false);
    setLegacy(null);
    setLoading(true);
    setError(null);
    setAttempt(n => n + 1);
  }, []);

  const mutateNative = useCallback(async (activity: Activity, action: () => Promise<InspectionSnapshot>): Promise<boolean> => {
    if (!desktop || !ready || pending.current) return false;
    pending.current = true;
    setActivity(activity);
    setError(null);
    try {
      acceptNative(await action());
      return true;
    } catch (cause) {
      // An ambiguous write must be resolved by reading the authoritative catalogue.
      setReady(false);
      setError(nativeError(cause));
      return false;
    } finally {
      pending.current = false;
      setActivity(null);
    }
  }, [desktop, ready, acceptNative]);

  const migrate = useCallback((copy: boolean): Promise<boolean> => {
    if (legacy === null || nativeToken.current !== null) return Promise.resolve(false);
    return mutateNative('migrating', () => migrateNativeInspections(copy ? legacy : []));
  }, [legacy, mutateNative]);

  const save = useCallback(async (identity: SaveInspectionResult): Promise<boolean> => {
    if (desktop) return legacy !== null ? false : mutateNative('saving', () => saveNativeInspection(nativeToken.current, identity));
    if (pending.current) return false;
    pending.current = true;
    setActivity('saving');
    setError(null);
    setCanClearIncompatible(false);
    try {
      await saveSaveInspectionMetadata(identity);
      await reload();
      return true;
    } catch (cause) {
      setError(toSaveLibraryError(cause));
      setCanClearIncompatible(isIncompatibleMetadataError(cause));
      return false;
    } finally {
      pending.current = false;
      setActivity(null);
    }
  }, [desktop, legacy, mutateNative, reload]);

  const remove = useCallback(async (id: string): Promise<boolean> => {
    if (desktop) {
      const expected = nativeToken.current;
      return legacy !== null || expected === null ? false : mutateNative('deleting', () => removeNativeInspection(expected, id));
    }
    if (pending.current) return false;
    pending.current = true;
    setActivity('deleting');
    setError(null);
    setCanClearIncompatible(false);
    try {
      await deleteSavedSaveInspectionMetadata(id);
      await reload();
      return true;
    } catch (cause) {
      setError(toSaveLibraryError(cause));
      setCanClearIncompatible(isIncompatibleMetadataError(cause));
      return false;
    } finally {
      pending.current = false;
      setActivity(null);
    }
  }, [desktop, legacy, mutateNative, reload]);

  const clearIncompatible = useCallback(async (): Promise<boolean> => {
    if (desktop) return false;
    if (pending.current) return false;
    pending.current = true;
    setActivity('deleting');
    setError(null);
    setCanClearIncompatible(false);
    try {
      await clearSavedSaveInspectionMetadata();
      await reload();
      return true;
    } catch (cause) {
      setError(toSaveLibraryError(cause));
      setCanClearIncompatible(isIncompatibleMetadataError(cause));
      return false;
    } finally {
      pending.current = false;
      setActivity(null);
    }
  }, [desktop, reload]);

  const importArchive = useCallback(async (preview: InspectionArchivePreview): Promise<boolean> => {
    if (!ready || pending.current || activity !== null || legacy !== null) return false;
    if (desktop) return mutateNative('importing', () => importNativeInspectionArchive(nativeToken.current,preview,items));
    pending.current = true;
    setActivity('importing');
    setError(null);
    try {
      setItems(await importSavedInspectionArchive(preview));
      return true;
    } catch {
      setError('Inspection metadata changed or could not be imported. Reload the library and preview the archive again.');
      // Re-read before another preview; an external tab may have updated storage.
      setReady(false);
      setLoading(true);
      setAttempt(n => n + 1);
      return false;
    } finally {
      pending.current = false;
      setActivity(null);
    }
  }, [ready, activity, legacy, desktop, mutateNative, items]);

  const clearError = useCallback(() => {
    setError(null);
    setCanClearIncompatible(false);
  }, []);

  return useMemo(() => ({
    items, loading, activity, error, canClearIncompatible, clearIncompatible,
    clearError, save, remove, desktop, ready, legacy, migrate, retry, importArchive
  }), [items, loading, activity, error, canClearIncompatible, clearIncompatible, clearError, save, remove, desktop, ready, legacy, migrate, retry, importArchive]);
}

function isIncompatibleMetadataError(cause: unknown): boolean {
  return cause instanceof Error && /not compatible with this version/.test(cause.message);
}

function toSaveLibraryError(cause: unknown): string {
  const message = cause instanceof Error ? cause.message : '';
  if (/already holds 50 saved save inspections/.test(message)) {
    return 'This browser already holds 50 saved save inspections. Delete one first.';
  }
  if (/not compatible with this version/.test(message)) {
    return 'Saved save inspection metadata is incompatible with this version. Clear the incompatible save metadata to continue; player exports will be preserved.';
  }
  if (/Unable to clear saved inspection metadata/.test(message)) {
    return 'Unable to clear saved inspection metadata. Check browser storage permissions and try again.';
  }
  if (/Unable to remove saved inspection metadata/.test(message)) {
    return 'Unable to remove saved inspection metadata. Check browser storage permissions and try again.';
  }
  if (/Unable to save inspection metadata/.test(message)) {
    return 'Unable to save inspection metadata locally. Check browser storage permissions and available disk space.';
  }
  return 'Could not access saved save metadata. Your original save remains untouched.';
}

function nativeError(cause: unknown): string {
  return cause instanceof Error ? cause.message : 'Could not access device inspection metadata. Reload ManagerHub to retry. Your original saves and previous browser data remain untouched.';
}
