import { OBSERVED_FM2013_GAME_DB_VERSIONS } from '@managerhub/domain/fm2013-schema';
import type { DecodedSaveEntityCounts } from '@managerhub/domain/fm2013-offline';

export const NATIVE_ENTITY_KINDS = ['player', 'staff', 'club', 'team', 'stadium', 'nation', 'competition'] as const;
export type NativeEntityKind = typeof NATIVE_ENTITY_KINDS[number];
export const NATIVE_PAGE_LIMIT = 100;

interface NativeIndexSummary {
  readonly gameDbVersion: number;
  readonly headerGameDate: string | null;
  readonly counts: DecodedSaveEntityCounts;
  readonly checksumVerified: boolean;
}

// The native repository includes compact indexed entity facts, not yet the complete football database.
export interface NativeSourceSelection {
  readonly id: string;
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
    readonly writeCapability: false;
  };
}

export interface NativeIdentity {
  readonly uid: number;
  readonly rowId: number;
  readonly name: string | null;
  readonly clubUid: number | null;
}

export interface NativeIdentityPage {
  readonly id: string;
  readonly kind: NativeEntityKind;
  readonly total: number;
  readonly offset: number;
  readonly records: readonly NativeIdentity[];
}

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
export const selectionId = (value: unknown): value is string => typeof value === 'string' && /^[1-9][0-9]{0,19}$/u.test(value);

function validIndex(value: unknown): value is NativeIndexSummary {
  return record(value) && exactKeys(value, ['gameDbVersion', 'headerGameDate', 'counts', 'checksumVerified']) &&
    (OBSERVED_FM2013_GAME_DB_VERSIONS as readonly number[]).includes(value.gameDbVersion as number) &&
    date(value.headerGameDate) && typeof value.checksumVerified === 'boolean' && record(value.counts) &&
    exactKeys(value.counts, countKeys) && Object.values(value.counts).every(count);
}

/** Reject unexpected fields, malformed payloads and any write-capable response. */
export function parseNativeSelection(value: unknown): NativeSourceSelection | null {
  if (value === null) return null;
  if (!record(value) || !exactKeys(value, ['id', 'source']) || !selectionId(value.id) || !record(value.source)) {
    throw new Error('Malformed native selection');
  }
  const source = value.source;
  if (!exactKeys(source, ['path', 'fileName', 'size', 'sha256', 'compressed', 'memberCount', 'summary', 'database', 'writeCapability']) ||
      !text(source.path, 32767) || !source.path || !text(source.fileName, 255) || !source.fileName ||
      !integer(source.size, 1, 256 * 1024 * 1024) || typeof source.sha256 !== 'string' ||
      !/^[a-f0-9]{64}$/u.test(source.sha256) || typeof source.compressed !== 'boolean' ||
      !integer(source.memberCount, 1, 10000) || !validIndex(source.database) || source.writeCapability !== false) {
    throw new Error('Malformed native source');
  }
  const summary = source.summary;
  if (summary !== null && (!record(summary) || !exactKeys(summary, ['databaseLabel', 'gameVersion', 'gameDate']) ||
      !text(summary.databaseLabel, 512) || !text(summary.gameVersion, 128) || !date(summary.gameDate))) {
    throw new Error('Malformed native save summary');
  }
  return value as unknown as NativeSourceSelection;
}

export function validNativeIdentity(value: unknown): value is NativeIdentity {
  return record(value) && exactKeys(value, ['uid', 'rowId', 'name', 'clubUid']) &&
    signedId(value.uid) && signedId(value.rowId) && (value.name === null || text(value.name, 1024)) &&
    (value.clubUid === null || signedId(value.clubUid));
}

export const nullableId = (value: unknown) => value === null || signedId(value);
export const nullableRange = (value: unknown, min: number, max: number) => value === null || integer(value, min, max);

export function parseDetailEnvelope(value: unknown, id: string, kind: NativeEntityKind, uid: number) {
  if (!selectionId(id) || !signedId(uid) || !record(value) || !exactKeys(value, ['id', 'kind', 'record']) ||
      value.id !== id || value.kind !== kind || !record(value.record) ||
      !validNativeIdentity(value.record.identity) || value.record.identity.uid !== uid) return null;
  return value.record;
}

export function parseNativePage(value: unknown, id: string, kind: NativeEntityKind, offset: number, limit: number): NativeIdentityPage {
  if (!record(value) || !exactKeys(value, ['id', 'kind', 'total', 'offset', 'records']) ||
      !selectionId(id) || value.id !== id || value.kind !== kind || !NATIVE_ENTITY_KINDS.includes(kind) ||
      !count(value.total) || !count(value.offset) || value.offset !== offset || value.offset > value.total ||
      !integer(limit, 1, NATIVE_PAGE_LIMIT) || !Array.isArray(value.records) ||
      value.records.length !== Math.min(limit, value.total - value.offset)) {
    throw new Error('Malformed native identity page');
  }
  let previousUid: number | null = null;
  for (const row of value.records) {
    if (!validNativeIdentity(row) || (previousUid !== null && row.uid <= previousUid)) {
      throw new Error('Malformed native identity');
    }
    previousUid = row.uid;
  }
  return value as unknown as NativeIdentityPage;
}
