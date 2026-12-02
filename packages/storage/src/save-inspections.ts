import { MAX_SAVED_SAVE_INSPECTIONS, isSaveIdentity, isSaveInspectionResult, toPersistedSaveIdentity } from '@managerhub/domain/save-library';
import { mergeInspectionArchive, previewInspectionArchive, readInspectionArchive, type InspectionArchivePreview } from '@managerhub/domain/inspection-archive';
import type { SaveIdentity } from '@managerhub/domain/types';
import type { SaveInspectionResult } from '@managerhub/domain/save-library';
import { SAVE_INSPECTIONS, openDatabase, openExistingDatabase, readRequest, transactionCompleted } from './database';

/** Return only validated metadata; original .fm file bytes are never stored. */
async function readInspections(db: IDBDatabase): Promise<SaveIdentity[]> {
  try {
    if (!db.objectStoreNames.contains(SAVE_INSPECTIONS)) return [];
    const tx = db.transaction(SAVE_INSPECTIONS, 'readonly');
    const rows = await readRequest<unknown[]>(tx.objectStore(SAVE_INSPECTIONS).getAll(undefined, MAX_SAVED_SAVE_INSPECTIONS + 1));
    if (rows.length > MAX_SAVED_SAVE_INSPECTIONS || !rows.every(isSaveIdentity)) {
      throw new Error('Saved save inspection metadata is not compatible with this version.');
    }
    return [...rows].sort((a, b) => b.importedAt.localeCompare(a.importedAt));
  } finally { db.close(); }
}

export async function listSavedSaveInspections(): Promise<SaveIdentity[]> {
  return readInspections(await openDatabase());
}

/** Same-WebView-origin copy preview. Never upgrade or clear previous storage. */
export async function listLegacySaveInspections(): Promise<SaveIdentity[]> {
  const db = await openExistingDatabase();
  return db ? readInspections(db) : [];
}

/** Explicit user action; persists the validated inspection record, never the source file. */
export async function saveSaveInspectionMetadata(identity: SaveInspectionResult): Promise<SaveIdentity> {
  // Validate the untrusted worker/UI result before projecting away ephemeral diagnostics.
  // Otherwise malformed arrays could throw inside toPersistedSaveIdentity before this boundary rejects them.
  if (!isSaveInspectionResult(identity)) {
    throw new Error('This inspection metadata is not valid for local storage.');
  }
  const persisted = toPersistedSaveIdentity(identity);
  if (!isSaveIdentity(persisted)) throw new Error('This inspection metadata is not valid for local storage.');
  const db = await openDatabase();
  try {
    const tx = db.transaction(SAVE_INSPECTIONS, 'readwrite');
    const completed = transactionCompleted(tx);
    const store = tx.objectStore(SAVE_INSPECTIONS);
    const existing = await readRequest<unknown>(store.get(identity.id));
    if (existing === undefined) {
      const count = await readRequest<number>(store.count());
      if (count >= MAX_SAVED_SAVE_INSPECTIONS) {
        tx.abort();
        await completed.catch(() => undefined);
        throw new Error('This browser already holds 50 saved save inspections. Delete one first.');
      }
    }
    store.put(persisted);
    await completed;
    return persisted;
  } catch (cause) {
    if (cause instanceof Error &&
        /already holds 50 saved save inspections|inspection metadata is not valid/.test(cause.message)) throw cause;
    throw new Error('Unable to save inspection metadata locally. Check browser storage permissions and available disk space.');
  } finally { db.close(); }
}

export async function deleteSavedSaveInspectionMetadata(id: string): Promise<void> {
  if (!id) throw new Error('A saved inspection ID is required.');
  const db = await openDatabase();
  try {
    const tx = db.transaction(SAVE_INSPECTIONS, 'readwrite');
    const completed = transactionCompleted(tx);
    tx.objectStore(SAVE_INSPECTIONS).delete(id);
    await completed;
  } catch {
    throw new Error('Unable to remove saved inspection metadata. Check browser storage permissions and try again.');
  } finally { db.close(); }
}


/** Clear only the incompatible inspection catalogue; player exports remain untouched. */
export async function clearSavedSaveInspectionMetadata(): Promise<void> {
  const db = await openDatabase();
  try {
    const tx = db.transaction(SAVE_INSPECTIONS, 'readwrite');
    const completed = transactionCompleted(tx);
    tx.objectStore(SAVE_INSPECTIONS).clear();
    await completed;
  } catch {
    throw new Error('Unable to clear saved inspection metadata. Check browser storage permissions and try again.');
  } finally { db.close(); }
}

/** Import is add-only, with the complete reviewed catalogue checked in one IDB transaction. */
export async function importSavedInspectionArchive(preview: InspectionArchivePreview): Promise<SaveIdentity[]> {
  // Crypto must finish before opening the IndexedDB transaction (which may auto-close on await).
  const source = await readInspectionArchive(JSON.stringify(preview.archive));
  const reviewed = previewInspectionArchive(source,preview.baseline);
  const db = await openDatabase();
  try {
    const tx = db.transaction(SAVE_INSPECTIONS, 'readwrite');
    const completed = transactionCompleted(tx);
    const store = tx.objectStore(SAVE_INSPECTIONS);
    try {
      const existing = await readRequest<unknown[]>(store.getAll(undefined, MAX_SAVED_SAVE_INSPECTIONS + 1));
      if (!existing.every(isSaveIdentity)) throw new Error('Invalid or incompatible inspection archive.');
      const merged = mergeInspectionArchive(reviewed, existing);
      const ids = new Set(existing.map(record => record.id));
      for (const record of merged) if (!ids.has(record.id)) store.add(record);
      await completed;
      return [...merged].sort((a,b) => b.importedAt.localeCompare(a.importedAt));
    } catch (cause) {
      // A failed IndexedDB request may already have aborted the transaction.
      try { tx.abort(); } catch { /* already closed */ }
      await completed.catch(() => undefined);
      throw cause;
    }
  } finally { db.close(); }
}
