import { decodeFootballWorkbench, encodeFootballWorkbench, MAX_WORKBENCH_RECORDS,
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
  readonly exceedsCapacity: boolean;
  readonly merged: readonly WorkbenchRecord<K>[];
}

/** Add-only; retain the original revision, never rebind a stale or cross-store record. */
export async function previewWorkbenchArchive<K extends WorkbenchKind>(encoded: string, storage: WorkbenchStorage,
  kind: K, binding: FootballWorkbenchBinding, existing: readonly WorkbenchRecord<K>[]): Promise<WorkbenchArchivePreview<K>> {
  checkSize(encoded);
  const value: unknown = JSON.parse(encoded);
  if (!hasExactKeys(value, ['schema','storage','kind','raw','sha256']) ||
      value.schema !== SCHEMA || value.storage !== storage || value.kind !== kind || typeof value.raw !== 'string' ||
      typeof value.sha256 !== 'string' || !/^[a-f0-9]{64}$/u.test(value.sha256)) throw new Error('invalid_workbench_archive');
  const incoming = decodeFootballWorkbench(value.raw, kind, binding);
  if (await digest(storage, kind, value.raw) !== value.sha256) throw new Error('invalid_workbench_archive');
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
    // The library's own encoded size limit also applies after merging.
    try { encodeFootballWorkbench(merged,kind,binding); }
    catch { exceedsCapacity = true; }
  }
  return { archive: encoded, additions, duplicates, conflicts, stale: additions.filter(r=>r.revision!==binding.revision).length, exceedsCapacity, merged };
}
