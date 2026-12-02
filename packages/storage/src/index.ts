import {
  MAX_SAVED_PLAYER_EXPORTS, isSavedPlayerExport, makeSavedPlayerExport, summarizeSavedExport, sameSavedPlayerExportSummary,
  type PlayerDataset, type SavedPlayerExport, type SavedPlayerExportSummary
} from '@managerhub/domain';
import { assertPlayerArchiveAddition, portablePlayerRecordFromValue, verifyPortablePlayerRecord, PLAYER_ARCHIVE_CONFLICT, type PortablePlayerRecord } from '@managerhub/domain/player-archive';
import { EXPORTS, SUMMARIES, openDatabase, openExistingDatabase, readRequest, transactionCompleted } from './database';

function isSummary(value: unknown): value is SavedPlayerExportSummary {
  if (!value || typeof value !== 'object') return false;
  const s = value as Partial<SavedPlayerExportSummary>;
  return typeof s.id === 'string' && typeof s.savedAt === 'string' &&
    typeof s.fileName === 'string' && typeof s.importedAt === 'string' &&
    typeof s.playerCount === 'number' && s.playerCount >= 1 && s.playerCount <= 20000 &&
    typeof s.attributeCount === 'number' && s.attributeCount >= 0;
}

export async function listSavedPlayerExports(): Promise<SavedPlayerExportSummary[]> {
  const db = await openDatabase();
  try {
    const transaction = db.transaction(SUMMARIES, 'readonly');
    const rows = await readRequest<unknown[]>(transaction.objectStore(SUMMARIES).getAll());
    if (!rows.every(isSummary)) throw new Error('Saved library metadata is not compatible with this version.');
    return [...rows].sort((a, b) => b.savedAt.localeCompare(a.savedAt));
  } finally { db.close(); }
}

export async function getSavedPlayerExport(id: string): Promise<SavedPlayerExport> {
  const db = await openDatabase();
  try {
    const tx = db.transaction(EXPORTS, 'readonly');
    const result: unknown = await readRequest(tx.objectStore(EXPORTS).get(id));
    if (!isSavedPlayerExport(result)) {
      throw new Error('This saved player export is missing, damaged or incompatible. Reimport the source export.');
    }
    return result;
  } finally { db.close(); }
}

/** Explicit user action; no automatic persistence of imported data. */
export async function savePlayerExport(dataset: PlayerDataset): Promise<SavedPlayerExportSummary> {
  if (!globalThis.crypto?.randomUUID) throw new Error('Secure browser context required to save local snapshots.');
  const record = makeSavedPlayerExport(dataset, crypto.randomUUID(), new Date().toISOString());
  const db = await openDatabase();
  try {
    // Read/write transaction serializes simultaneous browser-tab saves and the count check.
    const tx = db.transaction([EXPORTS, SUMMARIES], 'readwrite');
    const completed = transactionCompleted(tx);
    const count = await readRequest(tx.objectStore(SUMMARIES).count());
    if (count >= MAX_SAVED_PLAYER_EXPORTS) {
      tx.abort();
      await completed.catch(() => undefined);
      throw new Error('This browser already holds 20 saved exports. Delete an older export first.');
    }
    tx.objectStore(EXPORTS).add(record);
    tx.objectStore(SUMMARIES).add(summarizeSavedExport(record));
    await completed;
    return summarizeSavedExport(record);
  } catch (cause) {
    if (cause instanceof Error && /already holds 20/.test(cause.message)) throw cause;
    throw new Error('Unable to save this export locally. Check browser storage permissions and available disk space.');
  } finally { db.close(); }
}

export async function deleteSavedPlayerExport(id: string): Promise<void> {
  const db = await openDatabase();
  try {
    const tx = db.transaction([EXPORTS, SUMMARIES], 'readwrite');
    const completed = transactionCompleted(tx);
    tx.objectStore(EXPORTS).delete(id);
    tx.objectStore(SUMMARIES).delete(id);
    await completed;
  } finally { db.close(); }
}

export * from './historical-live-snapshots';

/** Same-origin migration probe. No data creation, schema upgrade, or roster bulk read. */
export async function listLegacyPlayerExports(): Promise<SavedPlayerExportSummary[]> {
  const db = await openExistingDatabase();
  if (!db) return [];
  try {
    const exports = db.objectStoreNames.contains(EXPORTS);
    const summaries = db.objectStoreNames.contains(SUMMARIES);
    if (!exports && !summaries) return [];
    if (!exports || !summaries) throw new Error('Previous player library has an incomplete schema.');
    const tx = db.transaction([EXPORTS, SUMMARIES], 'readonly');
    const [rows, keys] = await Promise.all([
      readRequest<unknown[]>(tx.objectStore(SUMMARIES).getAll(undefined, MAX_SAVED_PLAYER_EXPORTS + 1)),
      readRequest(tx.objectStore(EXPORTS).getAllKeys(undefined, MAX_SAVED_PLAYER_EXPORTS + 1))
    ]);
    if (rows.length > MAX_SAVED_PLAYER_EXPORTS || !rows.every(isSummary) ||
        rows.length !== keys.length || !rows.every(row => keys.includes(row.id)) ||
        new Set(rows.map(row => row.id)).size !== rows.length) {
      throw new Error('Previous player library metadata is not compatible with this version.');
    }
    return rows.sort((a,b) => b.savedAt.localeCompare(a.savedAt));
  } finally { db.close(); }
}

export async function readLegacyPlayerExport(id: string): Promise<SavedPlayerExport> {
  const db = await openExistingDatabase();
  if (!db) throw new Error('Previous player library is unavailable.');
  try {
    const tx = db.transaction([EXPORTS,SUMMARIES], 'readonly');
    const [record,summary] = await Promise.all([
      readRequest<unknown>(tx.objectStore(EXPORTS).get(id)),
      readRequest<unknown>(tx.objectStore(SUMMARIES).get(id))
    ]);
    if (!isSavedPlayerExport(record) || !isSummary(summary) || record.id !== id ||
        !sameSavedPlayerExportSummary(summary,summarizeSavedExport(record))) {
      throw new Error('Previous player export does not match its metadata.');
    }
    return record;
  } finally { db.close(); }
}

/** Read one selected saved roster and verify its existing summary, never all roster payloads. */
export async function readSavedPlayerArchive(id:string, expected:SavedPlayerExportSummary):Promise<PortablePlayerRecord> {
  const db=await openDatabase();
  try {
    const tx=db.transaction([EXPORTS,SUMMARIES],'readonly');
    const [record,summary]=await Promise.all([
      readRequest<unknown>(tx.objectStore(EXPORTS).get(id)),
      readRequest<unknown>(tx.objectStore(SUMMARIES).get(id))
    ]);
    if (!isSavedPlayerExport(record) || !isSummary(summary) || record.id!==id ||
        !sameSavedPlayerExportSummary(summary,expected) || !sameSavedPlayerExportSummary(summary,summarizeSavedExport(record)))
      throw new Error(PLAYER_ARCHIVE_CONFLICT);
    return await portablePlayerRecordFromValue(record);
  } finally {db.close();}
}

/** One transaction preserves record+summary atomically and compares the reviewed catalogue. */
export async function importSavedPlayerArchive(archive:PortablePlayerRecord,baseline:readonly SavedPlayerExportSummary[]):Promise<void> {
  const record=await verifyPortablePlayerRecord(archive);
  const db=await openDatabase();
  try {
    const tx=db.transaction([EXPORTS,SUMMARIES],'readwrite');
    const completed=transactionCompleted(tx);
    const summaries=tx.objectStore(SUMMARIES),exports=tx.objectStore(EXPORTS);
    try {
      const [rows,keys]=await Promise.all([
        readRequest<unknown[]>(summaries.getAll(undefined,MAX_SAVED_PLAYER_EXPORTS+1)),
        readRequest(exports.getAllKeys(undefined,MAX_SAVED_PLAYER_EXPORTS+1))
      ]);
      if (rows.length>MAX_SAVED_PLAYER_EXPORTS || !rows.every(isSummary) ||
          rows.length!==keys.length || !rows.every(row=>keys.includes(row.id)) ||
          new Set(rows.map(row=>row.id)).size!==rows.length) throw new Error(PLAYER_ARCHIVE_CONFLICT);
      assertPlayerArchiveAddition(archive,baseline,rows);
      exports.add(record);
      summaries.add(archive.summary);
      await completed;
    } catch(cause) {
      try {tx.abort();} catch { /* transaction may have aborted already */ }
      await completed.catch(()=>undefined);
      throw cause;
    }
  } finally {db.close();}
}
