import {
  isNativePlayerExport, MAX_SAVED_PLAYER_EXPORTS, sameSavedPlayerExportSummary,
  summarizeSavedExport, type SavedPlayerExport, type SavedPlayerExportSummary
} from './player-library';
import { localTextSha256 } from './local-content-hash';

const SCHEMA = 'managerhub.player-export-archive.v1';
export const MAX_PLAYER_EXPORT_BYTES = 48 * 1024 * 1024;
export const MAX_PLAYER_ARCHIVE_BYTES = MAX_PLAYER_EXPORT_BYTES + 256;
export const INVALID_PLAYER_ARCHIVE = 'Invalid or incompatible player archive.';
export const PLAYER_ARCHIVE_CONFLICT = 'Player library changed or contains a conflicting record. Reload and preview the archive again.';
export const PLAYER_ARCHIVE_LIMIT = 'Player archive exceeds the storage limit.';

export interface PortablePlayerRecord {
  readonly raw: string;
  readonly sha256: string;
  readonly summary: SavedPlayerExportSummary;
}

export function samePlayerArchiveBaseline(left: readonly SavedPlayerExportSummary[], right: readonly SavedPlayerExportSummary[]): boolean {
  if (left === right) return true;
  if (left.length !== right.length) return false;
  const byId = new Map(left.map(row=>[row.id,row]));
  return right.every(row=>{const other=byId.get(row.id);return !!other && sameSavedPlayerExportSummary(row,other);});
}

function checkRawLength(raw:string):void {
  if (!raw.length || raw.length>MAX_PLAYER_EXPORT_BYTES) throw new Error(PLAYER_ARCHIVE_LIMIT);
}

export function parsePortablePlayerRecord(raw:string):SavedPlayerExport {
  checkRawLength(raw);
  let value:unknown;
  try {value=JSON.parse(raw);} catch {throw new Error(INVALID_PLAYER_ARCHIVE);}
  // Exact compact serialization rejects duplicate fields and protects the existing
  // roster/content fingerprint, including original attribute/property order.
  if (!isNativePlayerExport(value) || JSON.stringify(value)!==raw) throw new Error(INVALID_PLAYER_ARCHIVE);
  return value;
}

async function bindRecord(raw:string,record:SavedPlayerExport):Promise<PortablePlayerRecord> {
  checkRawLength(raw);
  const summary=summarizeSavedExport(record);
  let sha256:string;
  try {sha256=await localTextSha256(raw,MAX_PLAYER_EXPORT_BYTES);} catch {throw new Error(PLAYER_ARCHIVE_LIMIT);}
  return {raw,summary,sha256};
}

export async function portablePlayerRecord(raw:string):Promise<PortablePlayerRecord> {
  return bindRecord(raw,parsePortablePlayerRecord(raw));
}

export async function portablePlayerRecordFromValue(record:unknown):Promise<PortablePlayerRecord> {
  if (!isNativePlayerExport(record)) throw new Error(INVALID_PLAYER_ARCHIVE);
  return bindRecord(JSON.stringify(record),record);
}

export async function verifyPortablePlayerRecord(archive:PortablePlayerRecord):Promise<SavedPlayerExport> {
  const record=parsePortablePlayerRecord(archive.raw);
  const bound=await bindRecord(archive.raw,record);
  if (bound.sha256!==archive.sha256 || !sameSavedPlayerExportSummary(bound.summary,archive.summary))
    throw new Error(INVALID_PLAYER_ARCHIVE);
  return record;
}

/** One archive per saved roster; the manifest or other roster payloads are never embedded. */
export function encodePlayerArchive(record:PortablePlayerRecord):string {
  return `{"schema":"${SCHEMA}","sha256":"${record.sha256}","record":${record.raw}}`;
}

export async function readPlayerArchive(raw:string):Promise<PortablePlayerRecord> {
  if (!raw.length || raw.length>MAX_PLAYER_ARCHIVE_BYTES)
    throw new Error(PLAYER_ARCHIVE_LIMIT);
  let value:{schema?:unknown;sha256?:unknown;record?:unknown};
  try {value=JSON.parse(raw);} catch {throw new Error(INVALID_PLAYER_ARCHIVE);}
  if (!value || typeof value!=='object' || Object.keys(value).length!==3 || value.schema!==SCHEMA ||
      typeof value.sha256!=='string' || !/^[a-f0-9]{64}$/.test(value.sha256) ||
      !Object.hasOwn(value,'record')) throw new Error(INVALID_PLAYER_ARCHIVE);
  const record=await portablePlayerRecordFromValue(value.record);
  // The exact canonical envelope also rejects duplicate keys (nested and top-level).
  // The fixed ASCII envelope is smaller than the extra 256-byte file allowance.
  if (record.sha256!==value.sha256 || encodePlayerArchive(record)!==raw) throw new Error(INVALID_PLAYER_ARCHIVE);
  return record;
}

/** Confirmation is add-only and tied to the reviewed compact catalogue. */
export function assertPlayerArchiveAddition(record:PortablePlayerRecord, baseline:readonly SavedPlayerExportSummary[], current:readonly SavedPlayerExportSummary[]):void {
  if (!samePlayerArchiveBaseline(baseline,current) || current.some(row=>row.id===record.summary.id))
    throw new Error(PLAYER_ARCHIVE_CONFLICT);
  if (current.length>=MAX_SAVED_PLAYER_EXPORTS) throw new Error(PLAYER_ARCHIVE_LIMIT);
}
