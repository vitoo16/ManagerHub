import { invoke } from '@tauri-apps/api/core';
import { sameInspectionCatalogues, type InspectionArchive, type InspectionArchivePreview, mergeInspectionArchive } from '@managerhub/domain/inspection-archive';
import type { SaveIdentity } from '@managerhub/domain';
import { isSaveIdentity, isSaveInspectionResult, MAX_SAVED_SAVE_INSPECTIONS, toPersistedSaveIdentity, type SaveInspectionResult } from '@managerhub/domain/save-library';
import { listLegacySaveInspections } from '@managerhub/storage/save-inspections';

const MAX_BYTES = 16 * 1024 * 1024;
const ERROR = 'Could not access device inspection metadata. Reload ManagerHub to retry. Your original saves and previous browser data remain untouched.';

export interface InspectionSnapshot {
  readonly token: string;
  readonly records: SaveIdentity[];
}

export interface NativeInspectionLoad {
  readonly snapshot: InspectionSnapshot | null;
  readonly legacy: SaveIdentity[] | null;
}

type Change = { readonly kind: 'copy'; readonly records: readonly SaveIdentity[] }
  | { readonly kind: 'import'; readonly archive: InspectionArchive }
  | { readonly kind: 'save'; readonly record: SaveIdentity }
  | { readonly kind: 'remove'; readonly id: string };

function validateRecords(value: unknown): value is SaveIdentity[] {
  return Array.isArray(value) && value.length <= MAX_SAVED_SAVE_INSPECTIONS &&
    value.every(isSaveIdentity) && new Set(value.map(record => record.id)).size === value.length;
}

function validateSnapshot(value: unknown): InspectionSnapshot {
  if (value === null || typeof value !== 'object') throw new Error(ERROR);
  const snapshot = value as Partial<InspectionSnapshot>;
  if (Object.keys(value).length !== 2 || typeof snapshot.token !== 'string' || !/^[a-f0-9]{64}$/.test(snapshot.token) ||
      !validateRecords(snapshot.records)) throw new Error(ERROR);
  return {token: snapshot.token, records: [...snapshot.records].sort((a,b) => b.importedAt.localeCompare(a.importedAt))};
}

async function load(): Promise<NativeInspectionLoad> {
  try {
    const response: unknown = await invoke('read_native_inspections');
    if (response !== null) return {snapshot: validateSnapshot(response), legacy: null};
    const records = await listLegacySaveInspections();
    if (!validateRecords(records)) throw new Error(ERROR);
    return {snapshot: null, legacy: records.length ? records : null};
  } catch { throw new Error(ERROR); }
}

// Coalesce only concurrent reads (including React's development remount).
// Never cache a settled snapshot, so Retry always observes current device storage.
let inFlight: Promise<NativeInspectionLoad> | null = null;
export function loadNativeInspections(): Promise<NativeInspectionLoad> {
  if (!inFlight) inFlight = load().finally(() => { inFlight = null; });
  return inFlight;
}

function sameRecord(a: SaveIdentity, b: SaveIdentity): boolean {
  return JSON.stringify(toPersistedSaveIdentity(a)) === JSON.stringify(toPersistedSaveIdentity(b));
}

function acknowledges(snapshot: InspectionSnapshot, action: Change, merged?: readonly SaveIdentity[]): boolean {
  if (action.kind === 'import') return merged !== undefined && sameInspectionCatalogues(snapshot.records,merged);
  if (action.kind === 'remove') return !snapshot.records.some(record => record.id === action.id);
  const expected = action.kind === 'copy' ? action.records : [action.record];
  if (action.kind === 'copy' && snapshot.records.length !== expected.length) return false;
  const byId = new Map(snapshot.records.map(record => [record.id,record]));
  return expected.every(record => {
    const saved = byId.get(record.id);
    return saved !== undefined && sameRecord(saved,record);
  });
}

async function change(expected: string | null, action: Change, merged?: readonly SaveIdentity[]): Promise<InspectionSnapshot> {
  const raw = JSON.stringify(action);
  if (new TextEncoder().encode(raw).length > MAX_BYTES + (action.kind === 'import' ? 256 : 0)) {
    throw new Error('Device inspection metadata exceeds the storage limit. Previous records remain unchanged.');
  }
  try {
    const response: unknown = await invoke('change_native_inspections',{expected,raw});
    const snapshot = validateSnapshot(response);
    if (!acknowledges(snapshot,action,merged)) throw new Error(ERROR);
    return snapshot;
  } catch (cause) {
    if (cause === 'storage_limit') throw new Error('Device inspection metadata exceeds the storage limit. Previous records remain unchanged.');
    throw new Error(ERROR);
  }
}

export function migrateNativeInspections(records: readonly SaveIdentity[]): Promise<InspectionSnapshot> {
  return change(null,{kind:'copy',records});
}

export function saveNativeInspection(expected: string | null, record: SaveInspectionResult): Promise<InspectionSnapshot> {
  if (!isSaveInspectionResult(record)) return Promise.reject(new Error('This inspection metadata is not valid for local storage.'));
  return change(expected,{kind:'save',record:toPersistedSaveIdentity(record)});
}

export function removeNativeInspection(expected: string, id: string): Promise<InspectionSnapshot> {
  return change(expected,{kind:'remove',id});
}

export function importNativeInspectionArchive(expected: string | null, preview: InspectionArchivePreview, current: readonly SaveIdentity[]): Promise<InspectionSnapshot> {
  const merged = mergeInspectionArchive(preview,current);
  return change(expected,{kind:'import',archive:preview.archive},merged);
}
