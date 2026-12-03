import { decodeFootballWorkbench, encodeFootballWorkbench, MAX_WORKBENCH_RECORDS, makeWorkbenchRecord,
  type FootballWorkbenchBinding, type WorkbenchKind, type WorkbenchRecord } from './football-workbench-library';
import { hasExactKeys } from './local-record-validation';
import { localContentSha256 } from './local-content-hash';

const SCHEMA = 'managerhub.football-workbench-archive.v1';
export const MAX_WORKBENCH_ARCHIVE_BYTES = 600_000;
export type WorkbenchStorage = 'browser' | 'native';
interface Archive {
  readonly schema: typeof SCHEMA;
  readonly storage: WorkbenchStorage;
  readonly kind: WorkbenchKind;
  readonly raw: string;
  readonly sha256: string;
}
const digest = (storage: WorkbenchStorage, kind: WorkbenchKind, raw: string) =>
  localContentSha256([SCHEMA, storage, kind, raw], MAX_WORKBENCH_ARCHIVE_BYTES);
const checkSize = (raw: string) => {
  if (!raw.length || raw.length > MAX_WORKBENCH_ARCHIVE_BYTES ||
      new TextEncoder().encode(raw).length > MAX_WORKBENCH_ARCHIVE_BYTES) throw new Error('workbench_capacity');
};

export async function createWorkbenchArchive<K extends WorkbenchKind>(raw: string, storage: WorkbenchStorage,
  kind: K, binding: FootballWorkbenchBinding): Promise<string> {
  decodeFootballWorkbench(raw, kind, binding);
  const archive: Archive = { schema: SCHEMA, storage, kind, raw, sha256: await digest(storage, kind, raw) };
  const encoded = JSON.stringify(archive);
  checkSize(encoded);
  return encoded;
}

export interface WorkbenchArchivePreview<K extends WorkbenchKind> {
  readonly archive: string;
  readonly additions: readonly WorkbenchRecord<K>[];
  readonly duplicates: number;
  readonly conflicts: number;
  readonly stale: number;
  readonly skipped: number;
  readonly exceedsCapacity: boolean;
  readonly merged: readonly WorkbenchRecord<K>[];
}

/** Parse the envelope before choosing the migration path. No digest or scope is trusted yet. */
function parseArchive(encoded: string): Archive {
  checkSize(encoded);
  const value: unknown = JSON.parse(encoded);
  if (!hasExactKeys(value, ['schema','storage','kind','raw','sha256']) ||
      value.schema !== SCHEMA || (value.storage !== 'browser' && value.storage !== 'native') ||
      !['contingency','leadership','training','continuity','review'].includes(value.kind as string) ||
      typeof value.raw !== 'string' || typeof value.sha256 !== 'string' || !/^[a-f0-9]{64}$/u.test(value.sha256))
    throw new Error('invalid_workbench_archive');
  return value as unknown as Archive;
}

export function workbenchArchiveStorage(encoded: string): WorkbenchStorage {
  return parseArchive(encoded).storage;
}

async function readArchive<K extends WorkbenchKind>(encoded: string, storage: WorkbenchStorage,
  kind: K, binding: FootballWorkbenchBinding): Promise<readonly WorkbenchRecord<K>[]> {
  const value = parseArchive(encoded);
  if (value.storage !== storage || value.kind !== kind ||
      await digest(storage,kind,value.raw) !== value.sha256) throw new Error('invalid_workbench_archive');
  return decodeFootballWorkbench(value.raw,kind,binding);
}

function mergeArchive<K extends WorkbenchKind>(encoded: string, incoming: readonly WorkbenchRecord<K>[],
  kind: K, binding: FootballWorkbenchBinding, existing: readonly WorkbenchRecord<K>[], skipped = 0): WorkbenchArchivePreview<K> {
  const canonical = decodeFootballWorkbench(encodeFootballWorkbench(existing,kind,binding),kind,binding);
  const known = new Map(canonical.map(record => [record.id, record]));
  const additions: WorkbenchRecord<K>[] = [];
  let duplicates = 0, conflicts = 0;
  for (const record of incoming) {
    const old = known.get(record.id);
    if (!old) additions.push(record);
    else if (JSON.stringify(old) === JSON.stringify(record)) duplicates++;
    else conflicts++;
  }
  const merged = [...canonical, ...additions];
  let exceedsCapacity = merged.length > MAX_WORKBENCH_RECORDS;
  if (!exceedsCapacity) {
    try { encodeFootballWorkbench(merged,kind,binding); }
    catch { exceedsCapacity = true; }
  }
  return { archive: encoded, additions, duplicates, conflicts, stale: additions.filter(r=>r.revision!==binding.revision).length,
    skipped, exceedsCapacity, merged };
}

/** Add-only; retain the original revision within the originating storage scheme. */
export async function previewWorkbenchArchive<K extends WorkbenchKind>(encoded: string, storage: WorkbenchStorage,
  kind: K, binding: FootballWorkbenchBinding, existing: readonly WorkbenchRecord<K>[]): Promise<WorkbenchArchivePreview<K>> {
  return mergeArchive(encoded,await readArchive(encoded,storage,kind,binding),kind,binding,existing);
}

/** Rust supplies the independently derived legacy binding; only exact current-revision records can be copied. */
export async function previewLegacyWorkbenchArchive<K extends WorkbenchKind>(encoded: string, kind: K,
  legacy: FootballWorkbenchBinding, native: FootballWorkbenchBinding, existing: readonly WorkbenchRecord<K>[]): Promise<WorkbenchArchivePreview<K>> {
  const incoming = await readArchive(encoded,'browser',kind,legacy);
  const matched = incoming.filter(record=>record.revision===legacy.revision);
  const rebound = matched.map(record=>makeWorkbenchRecord(kind,native,record.value,record.id,record.savedAt));
  return mergeArchive(encoded,rebound,kind,native,existing,incoming.length-matched.length);
}
