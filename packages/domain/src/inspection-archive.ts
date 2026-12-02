import { isSaveIdentity, MAX_SAVED_SAVE_INSPECTIONS, toPersistedSaveIdentity } from './save-library';
import { localContentSha256 } from './local-content-hash';
import type { SaveIdentity } from './types';

const SCHEMA = 'managerhub.inspection-archive.v1';
export const MAX_INSPECTION_ARCHIVE_BYTES = 16 * 1024 * 1024;
const INVALID = 'Invalid or incompatible inspection archive.';
const LIMIT = 'Inspection archive exceeds the storage limit.';
const CONFLICT = 'Inspection metadata changed. Reload the library and preview the archive again.';

export interface InspectionArchive {
  readonly schema: typeof SCHEMA;
  readonly records: readonly SaveIdentity[];
  readonly sha256: string;
}

export interface InspectionArchivePreview {
  readonly archive: InspectionArchive;
  readonly records: readonly SaveIdentity[];
  readonly baseline: readonly SaveIdentity[];
  readonly additions: readonly SaveIdentity[];
  readonly duplicates: readonly SaveIdentity[];
  readonly conflicts: readonly SaveIdentity[];
  readonly exceedsCapacity: boolean;
}

function boundedBytes(raw: string): Uint8Array<ArrayBuffer> {
  if (!raw.length || raw.length > MAX_INSPECTION_ARCHIVE_BYTES) throw new Error(LIMIT);
  const bytes = new TextEncoder().encode(raw);
  if (bytes.byteLength > MAX_INSPECTION_ARCHIVE_BYTES) throw new Error(LIMIT);
  return bytes;
}

/** Only persisted metadata is portable. Duplicate IDs and ephemeral binary probes are invalid. */
function validateRecords(value: unknown): SaveIdentity[] {
  if (!Array.isArray(value) || value.length > MAX_SAVED_SAVE_INSPECTIONS ||
      !Array.from(value).every(isSaveIdentity) || new Set(value.map(record => record.id)).size !== value.length) {
    throw new Error(INVALID);
  }
  return value;
}

function canonicalRecord(record: SaveIdentity): string {
  return JSON.stringify(toPersistedSaveIdentity(record));
}

export function sameInspectionCatalogues(left: readonly SaveIdentity[], right: readonly SaveIdentity[]): boolean {
  if (left === right) return true;
  if (left.length !== right.length) return false;
  const byId = new Map(left.map(record => [record.id, canonicalRecord(record)]));
  return right.every(record => byId.get(record.id) === canonicalRecord(record));
}

/** A checksum binds the exact UTF-8 payload, not a reserialized object or a verified game source. */
export async function createInspectionArchive(records: readonly SaveIdentity[]): Promise<string> {
  const persisted = validateRecords(records).map(toPersistedSaveIdentity);
  const archive: InspectionArchive = {schema:SCHEMA, records:persisted, sha256:await localContentSha256(persisted, MAX_INSPECTION_ARCHIVE_BYTES)};
  const raw = JSON.stringify(archive);
  boundedBytes(raw);
  return raw;
}

export async function readInspectionArchive(raw: string): Promise<{archive: InspectionArchive; records: SaveIdentity[]}> {
  boundedBytes(raw);
  let archive: InspectionArchive;
  try {
    archive = JSON.parse(raw) as InspectionArchive;
    if (!archive || typeof archive !== 'object' || Object.keys(archive).length !== 3 ||
        archive.schema !== SCHEMA || !Array.isArray(archive.records) ||
        typeof archive.sha256 !== 'string' || !/^[a-f0-9]{64}$/.test(archive.sha256) ||
        // Exact compact encoding rejects duplicate JSON keys, including nested ones.
        JSON.stringify(archive) !== raw) throw new Error(INVALID);
  } catch { throw new Error(INVALID); }
  const records = validateRecords(archive.records);
  if (await localContentSha256(records, MAX_INSPECTION_ARCHIVE_BYTES) !== archive.sha256) throw new Error(INVALID);
  return {archive, records};
}

export function previewInspectionArchive(
  source: {readonly archive: InspectionArchive; readonly records: readonly SaveIdentity[]},
  current: readonly SaveIdentity[]
): InspectionArchivePreview {
  validateRecords(current);
  validateRecords(source.records);
  const byId = new Map(current.map(record => [record.id, record]));
  const additions: SaveIdentity[] = [], duplicates: SaveIdentity[] = [], conflicts: SaveIdentity[] = [];
  for (const record of source.records) {
    const existing = byId.get(record.id);
    if (!existing) additions.push(record);
    else if (canonicalRecord(existing) === canonicalRecord(record)) duplicates.push(record);
    else conflicts.push(record);
  }
  const exceedsCapacity = current.length + additions.length > MAX_SAVED_SAVE_INSPECTIONS ||
    new TextEncoder().encode(JSON.stringify({schema:'managerhub.save-inspections.v1',records:[...current,...additions]})).length > MAX_INSPECTION_ARCHIVE_BYTES;
  return {...source, baseline:current, additions, duplicates, conflicts, exceedsCapacity};
}

/** Revalidate the reviewed baseline under the storage transaction before writing any row. */
export function mergeInspectionArchive(preview: InspectionArchivePreview, current: readonly SaveIdentity[]): readonly SaveIdentity[] {
  if (!sameInspectionCatalogues(preview.baseline,current)) throw new Error(CONFLICT);
  const plan = previewInspectionArchive(preview,current);
  if (plan.conflicts.length) throw new Error('Inspection archive contains conflicting records.');
  if (plan.exceedsCapacity) throw new Error(LIMIT);
  return [...current,...plan.additions];
}
