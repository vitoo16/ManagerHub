import {
  MAX_HISTORICAL_SNAPSHOTS, alignEditorToSavedRealism, isHistoricalSnapshotRecord, isHistoricalSnapshotSummary, parseHistoricalSnapshotRecord,
  sameHistoricalSnapshotSummary, toHistoricalSnapshotSummary, type HistoricalSnapshotMode, type HistoricalSnapshotRecord,
  type HistoricalSnapshotSummary
} from '@managerhub/domain';
import {
  assertHistoricalArchiveAddition, assertHistoricalArchiveCompanion, describeHistoricalProjection,
  HISTORICAL_ARCHIVE_COMPANION, HISTORICAL_ARCHIVE_CONFLICT, matchingHistoricalArchiveCompanion,
  historicalProjectionHash, portableHistoricalProjection, INVALID_HISTORICAL_ARCHIVE, type HistoricalArchive, type HistoricalArchiveDescriptor
} from '@managerhub/domain/historical-archive';
import {
  HISTORICAL_EDITOR_SNAPSHOTS, HISTORICAL_EDITOR_SUMMARIES,
  HISTORICAL_REALISM_SNAPSHOTS, HISTORICAL_REALISM_SUMMARIES,
  openDatabase, openExistingDatabase, readRequest, transactionCompleted
} from './database';

export type HistoricalSnapshotSaveResult =
  | { readonly status: 'saved'; readonly summary: HistoricalSnapshotSummary }
  | { readonly status: 'duplicate'; readonly summary: HistoricalSnapshotSummary }
  | { readonly status: 'upgraded'; readonly summary: HistoricalSnapshotSummary };

function storeNames(mode: HistoricalSnapshotMode): { data: string; summaries: string } {
  return mode === 'editor'
    ? { data: HISTORICAL_EDITOR_SNAPSHOTS, summaries: HISTORICAL_EDITOR_SUMMARIES }
    : { data: HISTORICAL_REALISM_SNAPSHOTS, summaries: HISTORICAL_REALISM_SUMMARIES };
}

export async function listHistoricalSnapshotSummaries(mode: HistoricalSnapshotMode): Promise<HistoricalSnapshotSummary[]> {
  const names = storeNames(mode);
  const db = await openDatabase();
  try {
    const tx = db.transaction(names.summaries, 'readonly');
    const rows = await readRequest<unknown[]>(tx.objectStore(names.summaries).getAll());
    const validRows = rows.filter(isHistoricalSnapshotSummary);
    if (validRows.length !== rows.length || validRows.some(row => row.mode !== mode)) {
      throw new Error('Saved historical snapshot metadata is incompatible with this version.');
    }
    return validRows.sort((a, b) => b.importedAt.localeCompare(a.importedAt));
  } finally { db.close(); }
}

export async function getHistoricalSnapshot(id: string, mode: HistoricalSnapshotMode): Promise<HistoricalSnapshotRecord> {
  if (!id) throw new Error('A historical snapshot ID is required.');
  const names = storeNames(mode);
  const db = await openDatabase();
  try {
    const tx = db.transaction(names.data, 'readonly');
    const value: unknown = await readRequest(tx.objectStore(names.data).get(id));
    const record = parseHistoricalSnapshotRecord(value);
    if (record.mode !== mode || record.id !== id) {
      throw new Error('This historical snapshot is missing, damaged or incompatible. Reimport the source capture.');
    }
    return record;
  } finally { db.close(); }
}

/** Device migration preview: inspect only one visibility mode, summaries and keys, no schema upgrade. */
export async function listLegacyHistoricalSnapshots(mode: HistoricalSnapshotMode): Promise<HistoricalSnapshotSummary[]> {
  const db = await openExistingDatabase();
  if (!db) return [];
  const names = storeNames(mode);
  try {
    const data = db.objectStoreNames.contains(names.data), summaries = db.objectStoreNames.contains(names.summaries);
    if (!data && !summaries) return [];
    if (!data || !summaries) throw new Error('Previous historical library metadata is incompatible.');
    const tx = db.transaction([names.data, names.summaries], 'readonly');
    const [rows, keys] = await Promise.all([
      readRequest<unknown[]>(tx.objectStore(names.summaries).getAll(undefined, MAX_HISTORICAL_SNAPSHOTS + 1)),
      readRequest(tx.objectStore(names.data).getAllKeys(undefined, MAX_HISTORICAL_SNAPSHOTS + 1))
    ]);
    if (rows.length > MAX_HISTORICAL_SNAPSHOTS || rows.length !== keys.length ||
        !rows.every(isHistoricalSnapshotSummary) || rows.some(row => row.mode !== mode || !keys.includes(row.id)) ||
        new Set(rows.map(row => row.id)).size !== rows.length ||
        new Set(rows.map(row => row.sourceSha256)).size !== rows.length) {
      throw new Error('Previous historical library metadata is incompatible.');
    }
    return rows.sort((a, b) => b.importedAt.localeCompare(a.importedAt));
  } finally { db.close(); }
}

/** Only called during explicitly approved migration, one projection at a time. */
export async function readLegacyHistoricalSnapshot(id: string, mode: HistoricalSnapshotMode): Promise<HistoricalSnapshotRecord> {
  const db = await openExistingDatabase();
  if (!db) throw new Error('Previous historical library is unavailable.');
  const names = storeNames(mode);
  try {
    const tx = db.transaction([names.data, names.summaries], 'readonly');
    const [value, summary] = await Promise.all([
      readRequest<unknown>(tx.objectStore(names.data).get(id)),
      readRequest<unknown>(tx.objectStore(names.summaries).get(id))
    ]);
    const record = parseHistoricalSnapshotRecord(value);
    if (record.id !== id || record.mode !== mode || !isHistoricalSnapshotSummary(summary) ||
        !sameHistoricalSnapshotSummary(summary, toHistoricalSnapshotSummary(record))) {
      throw new Error('Previous historical snapshot does not match its metadata.');
    }
    return record;
  } finally { db.close(); }
}

async function saveRecords(records: readonly HistoricalSnapshotRecord[], primaryMode: HistoricalSnapshotMode): Promise<HistoricalSnapshotSaveResult> {
  if (!records.length || records.some(record => !isHistoricalSnapshotRecord(record))) {
    throw new Error('The historical snapshot failed local-storage validation.');
  }
  if (records.some(record => record.mode === 'editor') && records.length !== 2) {
    throw new Error('Editor snapshots must be saved with their separately redacted Realism projection.');
  }
  const editor = records.find(record => record.mode === 'editor');
  const realism = records.find(record => record.mode === 'realism');
  if (editor && realism && (editor.id !== realism.id || editor.sourceSha256 !== realism.sourceSha256 ||
      editor.fileName !== realism.fileName || editor.sourceSize !== realism.sourceSize || editor.importedAt !== realism.importedAt)) {
    throw new Error('Editor and Realism projections do not belong to the same source capture.');
  }

  const names = [
    HISTORICAL_EDITOR_SNAPSHOTS, HISTORICAL_EDITOR_SUMMARIES,
    HISTORICAL_REALISM_SNAPSHOTS, HISTORICAL_REALISM_SUMMARIES
  ];
  const db = await openDatabase();
  try {
    const tx = db.transaction(names, 'readwrite');
    const completed = transactionCompleted(tx);
    const abort = async () => { tx.abort(); await completed.catch(() => undefined); };
    const duplicates = new Map<HistoricalSnapshotMode, HistoricalSnapshotSummary>();
    for (const record of records) {
      const summaryStore = tx.objectStore(storeNames(record.mode).summaries);
      const found: unknown = await readRequest(summaryStore.index('bySourceSha256').get(record.sourceSha256));
      if (found === undefined) continue;
      if (!isHistoricalSnapshotSummary(found) || found.mode !== record.mode || found.sourceSha256 !== record.sourceSha256) {
        await abort();
        throw new Error('Saved historical snapshot metadata is incompatible with this version.');
      }
      duplicates.set(record.mode, found);
    }

    // Duplicate in the requested visibility mode: do not allocate, overwrite or change metadata.
    const primaryDuplicate = duplicates.get(primaryMode);
    if (primaryDuplicate) {
      await abort();
      return { status: 'duplicate', summary: primaryDuplicate };
    }

    let toWrite = records;
    let upgraded = false;
    const existingRealismSummary = duplicates.get('realism');
    if (editor && existingRealismSummary) {
      // Reimporting Editor for a previously saved Realism-only source adds the missing
      // projection under the existing snapshot ID. The stored Realism bytes are untouched.
      const existingValue: unknown = await readRequest(
        tx.objectStore(HISTORICAL_REALISM_SNAPSHOTS).get(existingRealismSummary.id)
      );
      if (!isHistoricalSnapshotRecord(existingValue) || existingValue.mode !== 'realism') {
        await abort();
        throw new Error('Saved historical snapshot metadata is incompatible with this version.');
      }
      const stored = parseHistoricalSnapshotRecord(existingValue);
      const summary = toHistoricalSnapshotSummary(stored);
      if (summary.id !== existingRealismSummary.id || summary.sourceSha256 !== existingRealismSummary.sourceSha256 ||
          summary.fileName !== existingRealismSummary.fileName || summary.sourceSize !== existingRealismSummary.sourceSize ||
          summary.importedAt !== existingRealismSummary.importedAt ||
          summary.capturedAt !== existingRealismSummary.capturedAt ||
          summary.careerLabel !== existingRealismSummary.careerLabel ||
          summary.status !== existingRealismSummary.status || summary.playerCount !== existingRealismSummary.playerCount ||
          summary.coverageCount !== existingRealismSummary.coverageCount) {
        await abort();
        throw new Error('Saved historical snapshot metadata is incompatible with this version.');
      }
      toWrite = [alignEditorToSavedRealism(editor, stored)];
      upgraded = true;
    }

    // Capacity applies only to new projections, never to the already present Realism copy.
    for (const record of toWrite) {
      const count = await readRequest<number>(tx.objectStore(storeNames(record.mode).summaries).count());
      if (count >= MAX_HISTORICAL_SNAPSHOTS) {
        await abort();
        throw new Error('This browser already holds 10 historical snapshots in this mode. Delete one before importing another.');
      }
    }
    for (const record of toWrite) {
      const namesForMode = storeNames(record.mode);
      tx.objectStore(namesForMode.data).add(record);
      tx.objectStore(namesForMode.summaries).add(toHistoricalSnapshotSummary(record));
    }
    await completed;
    const primary = toWrite.find(record => record.mode === primaryMode);
    if (!primary) throw new Error('The requested historical snapshot mode is missing.');
    return { status: upgraded ? 'upgraded' : 'saved', summary: toHistoricalSnapshotSummary(primary) };
  } catch (cause) {
    if (cause instanceof Error && /10 historical snapshots|incompatible with this version|failed local-storage validation|must be saved with|do not belong|requested historical snapshot mode|Existing Realism capture is incompatible/.test(cause.message)) throw cause;
    if (cause instanceof DOMException && cause.name === 'QuotaExceededError') {
      throw new Error('Browser storage is full. Remove an older historical snapshot or free local storage space, then try again.');
    }
    throw new Error('Unable to save this historical snapshot locally. The source capture was not changed. Check browser storage permissions and available disk space.');
  } finally { db.close(); }
}

/** Realism imports persist only the redacted projection. */
export async function saveRealismHistoricalSnapshot(record: HistoricalSnapshotRecord): Promise<HistoricalSnapshotSaveResult> {
  if (record.mode !== 'realism') throw new Error('Only a Realism projection can be saved through this operation.');
  return saveRecords([record], 'realism');
}

/** Editor imports persist Editor and Realism projections atomically in separate object stores. */
export async function saveEditorHistoricalSnapshotPair(
  editor: HistoricalSnapshotRecord, realism: HistoricalSnapshotRecord
): Promise<HistoricalSnapshotSaveResult> {
  if (editor.mode !== 'editor' || realism.mode !== 'realism') {
    throw new Error('The paired historical snapshots must contain Editor and Realism projections.');
  }
  return saveRecords([editor, realism], 'editor');
}

export async function deleteHistoricalSnapshot(id: string): Promise<void> {
  if (!id) throw new Error('A historical snapshot ID is required.');
  const db = await openDatabase();
  try {
    const names = [
      HISTORICAL_EDITOR_SNAPSHOTS, HISTORICAL_EDITOR_SUMMARIES,
      HISTORICAL_REALISM_SNAPSHOTS, HISTORICAL_REALISM_SUMMARIES
    ];
    const tx = db.transaction(names, 'readwrite');
    const completed = transactionCompleted(tx);
    for (const name of names) tx.objectStore(name).delete(id);
    await completed;
  } catch {
    throw new Error('Unable to remove this historical snapshot from local storage.');
  } finally { db.close(); }
}

/** Explicit recovery action; clears only historical snapshot stores, never Player Lab or Save Library data. */
export async function clearHistoricalSnapshotLibrary(): Promise<void> {
  const db = await openDatabase();
  try {
    const names = [
      HISTORICAL_EDITOR_SNAPSHOTS, HISTORICAL_EDITOR_SUMMARIES,
      HISTORICAL_REALISM_SNAPSHOTS, HISTORICAL_REALISM_SUMMARIES
    ];
    const tx = db.transaction(names, 'readwrite');
    const completed = transactionCompleted(tx);
    for (const name of names) tx.objectStore(name).clear();
    await completed;
  } catch {
    throw new Error('Unable to clear the incompatible historical snapshot library.');
  } finally { db.close(); }
}

// A mode-specific read verifies payload and metadata in the same transaction.
async function archiveRaw(tx:IDBTransaction,mode:HistoricalSnapshotMode,id:string,expected:HistoricalSnapshotSummary):Promise<string|null> {
  const names=storeNames(mode);
  const [value,summary]=await Promise.all([
    readRequest<unknown>(tx.objectStore(names.data).get(id)),
    readRequest<unknown>(tx.objectStore(names.summaries).get(id))
  ]);
  if (value===undefined && summary===undefined) return null;
  if (!isHistoricalSnapshotRecord(value) || !isHistoricalSnapshotSummary(summary) ||
      !sameHistoricalSnapshotSummary(summary,expected) ||
      !sameHistoricalSnapshotSummary(toHistoricalSnapshotSummary(value),summary))
    throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
  return JSON.stringify(value);
}
async function readArchiveRaw(expected:HistoricalSnapshotSummary):Promise<string|null> {
  const db=await openDatabase();
  const names=storeNames(expected.mode);
  try {return await archiveRaw(db.transaction([names.data,names.summaries],'readonly'),expected.mode,expected.id,expected);}
  finally {db.close();}
}
async function readCompanion(editor:HistoricalSnapshotSummary):Promise<HistoricalArchive|null> {
  const raw=await readArchiveRaw({...editor,mode:'realism'});
  return raw===null?null:portableHistoricalProjection(raw,'realism',null);
}
async function readCompanionDescriptor(editor:HistoricalSnapshotSummary):Promise<HistoricalArchiveDescriptor|null> {
  const companion=await readCompanion(editor);
  return companion?{summary:companion.summary,binding:companion.binding,pairIdentity:companion.pairIdentity}:null;
}
/** Export the selected mode, reading the redacted sibling before the Editor projection. */
export async function readSavedHistoricalArchive(expected:HistoricalSnapshotSummary):Promise<HistoricalArchive> {
  // Retain only binding metadata while opening the second projection.
  const descriptor=expected.mode==='editor'?await readCompanionDescriptor(expected):null;
  if (expected.mode==='editor' && !descriptor) throw new Error(HISTORICAL_ARCHIVE_COMPANION);
  const raw=await readArchiveRaw(expected);
  if (raw===null) throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
  const archive=await portableHistoricalProjection(raw,expected.mode,descriptor?.binding.sha256??null);
  if (descriptor) assertHistoricalArchiveCompanion(archive,descriptor);
  return archive;
}
async function verifiedCompanion(archive:HistoricalArchiveDescriptor):Promise<HistoricalArchive|null> {
  if (archive.summary.mode==='realism') return null;
  const sibling=await readCompanion(archive.summary);
  if (!sibling) throw new Error(HISTORICAL_ARCHIVE_COMPANION);
  assertHistoricalArchiveCompanion(archive,sibling);
  return sibling;
}
export async function checkSavedHistoricalArchiveCompanion(archive:HistoricalArchiveDescriptor):Promise<boolean> {
  try {await verifiedCompanion(archive);return true;}
  catch(cause) {
    if (cause instanceof Error && [HISTORICAL_ARCHIVE_COMPANION,HISTORICAL_ARCHIVE_CONFLICT].includes(cause.message)) return false;
    throw cause;
  }
}

/** Add the reviewed projection only. No alignment, replacement or hidden-mode fallback. */
export async function importSavedHistoricalArchive(archive:HistoricalArchive,baseline:readonly HistoricalSnapshotSummary[]):Promise<void> {
  if (archive.summary.mode==='realism' && archive.binding.realismSha256!==null) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  if (await historicalProjectionHash(archive.raw)!==archive.binding.sha256) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  let companion=await verifiedCompanion(archive);
  const mode=archive.summary.mode,names=storeNames(mode),realism=storeNames('realism');
  const db=await openDatabase();
  try {
    const tx=db.transaction(mode==='editor'?[names.data,names.summaries,realism.data,realism.summaries]:[names.data,names.summaries],'readwrite');
    const completed=transactionCompleted(tx);
    try {
      const [rows,keys]=await Promise.all([
        readRequest<unknown[]>(tx.objectStore(names.summaries).getAll(undefined,MAX_HISTORICAL_SNAPSHOTS+1)),
        readRequest(tx.objectStore(names.data).getAllKeys(undefined,MAX_HISTORICAL_SNAPSHOTS+1))
      ]);
      if (rows.length>MAX_HISTORICAL_SNAPSHOTS || rows.length!==keys.length || !rows.every(isHistoricalSnapshotSummary) ||
          rows.some(row=>row.mode!==mode||!keys.includes(row.id)) ||
          new Set(rows.map(row=>row.sourceSha256)).size!==rows.length)
        throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
      assertHistoricalArchiveAddition(archive,baseline,rows);
      // A crypto promise cannot run inside a live IDB transaction. Compare
      // exact reviewed companion bytes again under the same write lock instead.
      if (companion && (!matchingHistoricalArchiveCompanion(archive.summary,companion.summary) ||
          await archiveRaw(tx,'realism',companion.summary.id,companion.summary)!==companion.raw))
        throw new Error(HISTORICAL_ARCHIVE_COMPANION);
      companion=null;
      const {record,summary,pairIdentity}=describeHistoricalProjection(archive.raw,mode);
      if (!sameHistoricalSnapshotSummary(summary,archive.summary)||pairIdentity!==archive.pairIdentity) throw new Error(INVALID_HISTORICAL_ARCHIVE);
      tx.objectStore(names.data).add(record);
      tx.objectStore(names.summaries).add(archive.summary);
      await completed;
    } catch(cause) {
      try {tx.abort();} catch { /* already aborted */ }
      await completed.catch(()=>undefined);
      throw cause;
    }
  } finally {db.close();}
}
