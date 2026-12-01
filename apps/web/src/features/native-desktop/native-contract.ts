import { OBSERVED_FM2013_GAME_DB_VERSIONS } from '@managerhub/domain/fm2013-schema';
import type { DecodedSaveEntityCounts, DecodedSaveHuman, DecodedSaveMode } from '@managerhub/domain/fm2013-offline';

export const NATIVE_ENTITY_KINDS = ['player', 'staff', 'club', 'team', 'stadium', 'nation', 'competition'] as const;
export type NativeEntityKind = typeof NATIVE_ENTITY_KINDS[number];
export const NATIVE_PAGE_LIMIT = 100;
export const NATIVE_SORTS = ['uid_asc', 'uid_desc', 'name_asc', 'name_desc'] as const;
export type NativeIdentitySort = typeof NATIVE_SORTS[number];
export interface NativeIdentityQuery {
  readonly search: string;
  readonly clubUid: number | null;
  readonly sort: NativeIdentitySort;
}
export const DEFAULT_NATIVE_QUERY: NativeIdentityQuery = { search: '', clubUid: null, sort: 'uid_asc' };

interface NativeIndexSummary {
  readonly gameDbVersion: number;
  readonly headerGameDate: string | null;
  readonly counts: DecodedSaveEntityCounts;
  readonly checksumVerified: boolean;
}

// The native repository includes compact indexed entity facts, not yet the complete football database.
export interface NativeSessionContext {
  readonly mode: DecodedSaveMode;
  readonly managedClub: { readonly uid: number; readonly name: string; readonly playerCount: number } | null;
}

export interface NativeDraftStatus {
  readonly changedFields: number;
  readonly undoCount: number;
  readonly redoCount: number;
  readonly historyTruncated: boolean;
}

export interface NativeSourceSelection {
  readonly id: string;
  readonly sessionId: string;
  readonly context: NativeSessionContext;
  readonly draftPending: boolean;
  readonly draft: NativeDraftStatus | null;
  readonly source: {
    readonly path: string;
    readonly fileName: string;
    readonly size: number;
    readonly sha256: string;
    readonly compressed: boolean;
    readonly memberCount: number;
    readonly summary: {
      readonly databaseLabel: string;
      readonly gameVersion: string;
      readonly gameDate: string | null;
    } | null;
    readonly database: NativeIndexSummary;
    readonly managedHumans: readonly DecodedSaveHuman[];
    readonly languageDb: {
      readonly fileName: string; readonly size: number; readonly sha256: string;
      readonly version: number; readonly languageId: number;
    } | null;
    readonly writeCapability: false;
  };
}

export interface NativeIdentity {
  readonly uid: number;
  readonly rowId: number;
  readonly name: string | null;
  readonly clubUid: number | null;
}

export interface NativePage<T> {
  readonly id: string;
  readonly kind: NativeEntityKind;
  readonly total: number;
  readonly offset: number;
  readonly query: NativeIdentityQuery;
  readonly records: readonly T[];
}

export type NativeIdentityPage = NativePage<NativeIdentity>;

const countFields = {
  players: true, staff: true, humans: true, clubs: true, teams: true, stadiums: true, nations: true,
  competitions: true, cities: true, awards: true, injuries: true, derbies: true, currencies: true,
  languages: true, totalPersons: true
} satisfies Record<keyof DecodedSaveEntityCounts, true>;
const countKeys = Object.keys(countFields);
export const record = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
export const exactKeys = (value: Record<string, unknown>, keys: readonly string[]) =>
  Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));
export const text = (value: unknown, maximum: number): value is string =>
  typeof value === 'string' && value.length <= maximum;
export const integer = (value: unknown, minimum: number, maximum: number): value is number =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= minimum && value <= maximum;
export const date = (value: unknown) => value === null || (typeof value === 'string' && /^\d{4}-\d{2}-\d{2}$/u.test(value));
export const count = (value: unknown): value is number => integer(value, 0, 2_000_000);
export const signedId = (value: unknown): value is number => integer(value, -0x80000000, 0x7fffffff);
export const selectionId = (value: unknown): value is string => typeof value === 'string' && /^[1-9][0-9]{0,19}$/u.test(value) && BigInt(value) <= 18446744073709551615n;

function validIndex(value: unknown): value is NativeIndexSummary {
  return record(value) && exactKeys(value, ['gameDbVersion', 'headerGameDate', 'counts', 'checksumVerified']) &&
    (OBSERVED_FM2013_GAME_DB_VERSIONS as readonly number[]).includes(value.gameDbVersion as number) &&
    date(value.headerGameDate) && typeof value.checksumVerified === 'boolean' && record(value.counts) &&
    exactKeys(value.counts, countKeys) && Object.values(value.counts).every(count);
}

function validContext(value: unknown): value is NativeSessionContext {
  if (!record(value) || !exactKeys(value, ['mode', 'managedClub']) || (value.mode !== 'realism' && value.mode !== 'editor')) return false;
  const club = value.managedClub;
  return club === null || (record(club) && exactKeys(club, ['uid', 'name', 'playerCount']) &&
    signedId(club.uid) && text(club.name, 1024) && integer(club.playerCount, 1, 2_000_000));
}

/** Reject unexpected fields, malformed payloads and any write-capable response. */
export function parseNativeSelection(value: unknown): NativeSourceSelection | null {
  if (value === null) return null;
  if (!record(value) || !exactKeys(value, ['id', 'sessionId', 'context', 'source', 'draftPending', 'draft']) || !selectionId(value.id) || !selectionId(value.sessionId) || BigInt(value.id) < BigInt(value.sessionId) || !validContext(value.context) || !record(value.source)) {
    throw new Error('Malformed native selection');
  }
  const draft = value.draft;
  if (typeof value.draftPending !== 'boolean' || (value.context.mode === 'realism' ? draft !== null :
    !record(draft) || !exactKeys(draft, ['changedFields', 'undoCount', 'redoCount', 'historyTruncated']) ||
    !integer(draft.changedFields, 0, 20_000) || !integer(draft.undoCount, 0, 100) || !integer(draft.redoCount, 0, 100) ||
    draft.undoCount + draft.redoCount > 100 || typeof draft.historyTruncated !== 'boolean' ||
    value.draftPending !== (draft.changedFields + draft.undoCount + draft.redoCount > 0))) {
    throw new Error('Malformed native draft status');
  }
  const source = value.source;
  if (!exactKeys(source, ['path', 'fileName', 'size', 'sha256', 'compressed', 'memberCount', 'summary', 'database', 'managedHumans', 'languageDb', 'writeCapability']) ||
      !text(source.path, 32767) || !source.path || !text(source.fileName, 255) || !source.fileName ||
      !integer(source.size, 1, 256 * 1024 * 1024) || typeof source.sha256 !== 'string' ||
      !/^[a-f0-9]{64}$/u.test(source.sha256) || typeof source.compressed !== 'boolean' ||
      !integer(source.memberCount, 1, 10000) || !validIndex(source.database) || source.writeCapability !== false) {
    throw new Error('Malformed native source');
  }
  if (value.context.managedClub && value.context.managedClub.playerCount > source.database.counts.players) {
    throw new Error('Malformed native managed club');
  }
  const summary = source.summary;
  if (summary !== null && (!record(summary) || !exactKeys(summary, ['databaseLabel', 'gameVersion', 'gameDate']) ||
      !text(summary.databaseLabel, 512) || !text(summary.gameVersion, 128) || !date(summary.gameDate))) {
    throw new Error('Malformed native save summary');
  }
  if (!Array.isArray(source.managedHumans) || source.managedHumans.length > 256 ||
      !source.managedHumans.every(row => record(row) && exactKeys(row, ['personUid', 'personRowId', 'managerName', 'clubUid', 'clubName']) &&
        nullableId(row.personUid) && nullableId(row.personRowId) && nullableId(row.clubUid) &&
        text(row.managerName, 1024) && text(row.clubName, 1024))) throw new Error('Malformed native managed humans');
  const lang = source.languageDb;
  if (lang !== null && (!record(lang) || !exactKeys(lang, ['fileName', 'size', 'sha256', 'version', 'languageId']) ||
      !text(lang.fileName, 255) || !lang.fileName || !integer(lang.size, 20, 128 * 1024 * 1024) ||
      typeof lang.sha256 !== 'string' || !/^[a-f0-9]{64}$/u.test(lang.sha256) ||
      !(OBSERVED_FM2013_GAME_DB_VERSIONS as readonly number[]).includes(lang.version as number) ||
      !integer(lang.languageId, 0, 0xffffffff))) throw new Error('Malformed native language database');
  return value as unknown as NativeSourceSelection;
}

export function validNativeIdentity(value: unknown): value is NativeIdentity {
  return record(value) && exactKeys(value, ['uid', 'rowId', 'name', 'clubUid']) &&
    signedId(value.uid) && signedId(value.rowId) && (value.name === null || text(value.name, 1024)) &&
    (value.clubUid === null || signedId(value.clubUid));
}

export const nullableId = (value: unknown) => value === null || signedId(value);
export const nullableRange = (value: unknown, min: number, max: number) => value === null || integer(value, min, max);

export function parseDetailEnvelope(value: unknown, id: string, kind: NativeEntityKind, uid: number, mode: DecodedSaveMode) {
  if ((mode !== 'editor' && mode !== 'realism') || !selectionId(id) || !signedId(uid) || !record(value) || !exactKeys(value, ['id', 'mode', 'kind', 'record']) ||
      value.id !== id || value.mode !== mode || value.kind !== kind || !record(value.record) ||
      !validNativeIdentity(value.record.identity) || value.record.identity.uid !== uid) return null;
  return value.record as Record<string, unknown> & { identity: NativeIdentity };
}

export function parsePage<T>(value: unknown, id: string, kind: NativeEntityKind, offset: number, limit: number,
  query: NativeIdentityQuery, identityOf: (value: unknown) => NativeIdentity | null): NativePage<T> {
  if (!record(value) || !exactKeys(value, ['id', 'kind', 'total', 'offset', 'query', 'records']) ||
      !selectionId(id) || value.id !== id || value.kind !== kind || !NATIVE_ENTITY_KINDS.includes(kind) ||
      !count(value.total) || !count(value.offset) || value.offset !== offset || value.offset > value.total ||
      !integer(limit, 1, NATIVE_PAGE_LIMIT) || !Array.isArray(value.records) ||
      value.records.length !== Math.min(limit, value.total - value.offset) ||
      !record(value.query) || !exactKeys(value.query, ['search', 'clubUid', 'sort']) ||
      value.query.search !== query.search || value.query.clubUid !== query.clubUid || value.query.sort !== query.sort ||
      !text(query.search, 512) || !nullableId(query.clubUid) || !NATIVE_SORTS.includes(query.sort)) {
    throw new Error('Malformed native identity page');
  }
  const seen = new Set<number>();
  let previousUid: number | null = null;
  for (const item of value.records) {
    const row = identityOf(item);
    if (!row || seen.has(row.uid) || (query.clubUid !== null && row.clubUid !== query.clubUid) ||
        (previousUid !== null && ((query.sort === 'uid_asc' && row.uid <= previousUid) ||
          (query.sort === 'uid_desc' && row.uid >= previousUid)))) {
      throw new Error('Malformed native identity');
    }
    seen.add(row.uid);
    previousUid = row.uid;
  }
  return value as unknown as NativePage<T>;
}

export function parseNativePage(value: unknown, id: string, kind: NativeEntityKind, offset: number, limit: number,
  query: NativeIdentityQuery = DEFAULT_NATIVE_QUERY): NativeIdentityPage {
  return parsePage<NativeIdentity>(value, id, kind, offset, limit, query, item => validNativeIdentity(item) ? item : null);
}

/** Structural JSON equality for exact native echoes, independent of object key order. */
export function sameJson(a: unknown,b: unknown): boolean {
  if(a===b)return true;
  if(Array.isArray(a)&&Array.isArray(b))return a.length===b.length&&a.every((v,i)=>sameJson(v,b[i]));
  return record(a)&&record(b)&&exactKeys(a,Object.keys(b))&&Object.keys(b).every(k=>sameJson(a[k],b[k]));
}
