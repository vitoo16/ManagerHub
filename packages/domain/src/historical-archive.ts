import {
  isHistoricalSnapshotRecord, MAX_HISTORICAL_SNAPSHOTS, sameHistoricalSnapshotSummary,
  toHistoricalSnapshotSummary, type HistoricalSnapshotMode as Mode, type HistoricalSnapshotRecord as Record,
  type HistoricalSnapshotSummary as Summary
} from './historical-live-snapshot';
import { localTextSha256 } from './local-content-hash';

const SCHEMA = 'managerhub.historical-projection-archive.v1';
export const MAX_HISTORICAL_PROJECTION_BYTES = 192 * 1024 * 1024;
export const MAX_HISTORICAL_ARCHIVE_BYTES = MAX_HISTORICAL_PROJECTION_BYTES + 256;
export const INVALID_HISTORICAL_ARCHIVE = 'Invalid or incompatible historical archive.';
export const HISTORICAL_ARCHIVE_MODE = 'This archive belongs to another visibility mode. Switch modes before opening it.';
export const HISTORICAL_ARCHIVE_CONFLICT = 'The historical library changed or contains a conflicting snapshot. Review the archive again.';
export const HISTORICAL_ARCHIVE_LIMIT = 'The historical archive or library exceeds the storage limit.';
export const HISTORICAL_ARCHIVE_COMPANION = 'Restore the exact matching Realism archive first. The Editor projection cannot be restored alone.';

export interface HistoricalArchiveBinding {
  readonly sha256:string;
  readonly realismSha256:string|null;
}
export interface HistoricalArchiveDescriptor {
  readonly summary:Summary;
  readonly binding:HistoricalArchiveBinding;
  readonly pairIdentity:string;
}
export interface HistoricalArchive extends HistoricalArchiveDescriptor {
  readonly raw:string;
}

const hash = (value:unknown):value is string => typeof value==='string' && /^[a-f0-9]{64}$/.test(value);
function validBinding(mode:Mode,binding:HistoricalArchiveBinding):boolean {
  return hash(binding.sha256) && (mode==='realism'?binding.realismSha256===null:hash(binding.realismSha256));
}
export function sameHistoricalArchiveBaseline(left:readonly Summary[],right:readonly Summary[]):boolean {
  return left.length===right.length && left.every(row=>right.some(other=>sameHistoricalSnapshotSummary(row,other)));
}
export function matchingHistoricalArchiveCompanion(editor:Summary,realism:Summary):boolean {
  return editor.mode==='editor' && realism.mode==='realism' && sameHistoricalSnapshotSummary({...editor,mode:'realism'},realism);
}
export function sameHistoricalArchiveDescriptor(a:HistoricalArchiveDescriptor,b:HistoricalArchiveDescriptor):boolean {
  return sameHistoricalSnapshotSummary(a.summary,b.summary) && a.binding.sha256===b.binding.sha256 &&
    a.binding.realismSha256===b.binding.realismSha256 && a.pairIdentity===b.pairIdentity;
}
export function historicalArchiveCollision(summary:Summary,items:readonly Summary[]):Summary|undefined {
  return items.find(row=>row.id===summary.id || row.sourceSha256===summary.sourceSha256);
}
export function assertHistoricalArchiveAddition(archive:HistoricalArchiveDescriptor,baseline:readonly Summary[],items:readonly Summary[]):void {
  if (!sameHistoricalArchiveBaseline(baseline,items) || historicalArchiveCollision(archive.summary,items)) throw new Error(HISTORICAL_ARCHIVE_CONFLICT);
  if (items.length>=MAX_HISTORICAL_SNAPSHOTS) throw new Error(HISTORICAL_ARCHIVE_LIMIT);
}
function checkLength(raw:string,limit=MAX_HISTORICAL_PROJECTION_BYTES):void {
  if (!raw.length || raw.length>limit) throw new Error(HISTORICAL_ARCHIVE_LIMIT);
}
function identity(record:Record):string {
  const career=record.snapshot.careerId;
  // Existing native pair identity is game date, ordered native player IDs/kinds and career evidence.
  return JSON.stringify([record.snapshot.gameDate.value,career.value,career.verification,career.missingReason,
    record.snapshot.players.map(p=>[p.nativeId,p.nativeKind])]);
}
/** Strict validation; callers keep only compact identity metadata for preview. */
export function describeHistoricalProjection(raw:string,mode:Mode):{summary:Summary;pairIdentity:string;record:Record} {
  checkLength(raw);
  let value:unknown;
  try {value=JSON.parse(raw);} catch {throw new Error(INVALID_HISTORICAL_ARCHIVE);}
  if (!isHistoricalSnapshotRecord(value) || value.mode!==mode || JSON.stringify(value)!==raw) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  return {summary:toHistoricalSnapshotSummary(value),pairIdentity:identity(value),record:value};
}
export async function historicalProjectionHash(raw:string):Promise<string> {
  checkLength(raw);
  try {return await localTextSha256(raw,MAX_HISTORICAL_PROJECTION_BYTES);}
  catch {throw new Error(HISTORICAL_ARCHIVE_LIMIT);}
}
export async function portableHistoricalProjection(raw:string,mode:Mode,realismSha256:string|null):Promise<HistoricalArchive> {
  const {summary,pairIdentity}=describeHistoricalProjection(raw,mode);
  const binding={sha256:await historicalProjectionHash(raw),realismSha256};
  if (!validBinding(mode,binding)) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  return {raw,summary,pairIdentity,binding};
}
export function assertHistoricalArchiveCompanion(editor:HistoricalArchiveDescriptor,realism:HistoricalArchiveDescriptor):void {
  if (!matchingHistoricalArchiveCompanion(editor.summary,realism.summary) ||
      editor.binding.realismSha256!==realism.binding.sha256 || editor.pairIdentity!==realism.pairIdentity)
    throw new Error(HISTORICAL_ARCHIVE_COMPANION);
}
function prefix(mode:Mode,binding:HistoricalArchiveBinding):string {
  return `{"schema":"${SCHEMA}","mode":"${mode}","sha256":"${binding.sha256}","realismSha256":${JSON.stringify(binding.realismSha256)},"record":`;
}
/** Read the bounded prefix before the rest of a selected file; reject another visibility mode. */
export function historicalArchiveHeader(raw:string,mode:Mode):{binding:HistoricalArchiveBinding;length:number} {
  const match=/^\{"schema":"managerhub\.historical-projection-archive\.v1","mode":"(realism|editor)","sha256":"([a-f0-9]{64})","realismSha256":(null|"[a-f0-9]{64}"),"record":/.exec(raw.slice(0,256));
  if (!match) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  if (match[1]!==mode) throw new Error(HISTORICAL_ARCHIVE_MODE);
  const binding={sha256:match[2]!,realismSha256:match[3]==='null'?null:match[3]!.slice(1,-1)};
  if (!validBinding(mode,binding)) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  return {binding,length:match[0].length};
}
export function historicalArchiveParts(archive:HistoricalArchive):string[] {
  return [prefix(archive.summary.mode,archive.binding),archive.raw,'}'];
}
export function encodeHistoricalArchive(archive:HistoricalArchive):string {
  return historicalArchiveParts(archive).join('');
}
export async function readHistoricalArchive(raw:string,mode:Mode):Promise<HistoricalArchive> {
  checkLength(raw,MAX_HISTORICAL_ARCHIVE_BYTES);
  const {binding,length}=historicalArchiveHeader(raw,mode);
  if (!raw.endsWith('}')) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  const archive=await portableHistoricalProjection(raw.slice(length,-1),mode,binding.realismSha256);
  if (archive.binding.sha256!==binding.sha256) throw new Error(INVALID_HISTORICAL_ARCHIVE);
  return archive;
}
export async function verifyHistoricalArchive(archive:HistoricalArchive):Promise<void> {
  const actual=await portableHistoricalProjection(archive.raw,archive.summary.mode,archive.binding.realismSha256);
  if (!sameHistoricalArchiveDescriptor(actual,archive)) throw new Error(INVALID_HISTORICAL_ARCHIVE);
}
