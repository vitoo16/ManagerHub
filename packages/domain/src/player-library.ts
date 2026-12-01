import { ATTRIBUTE_LABELS, type PlayerDataset } from './player-import';

/** Versioned local snapshot. Never stores raw .fm saves or executable HTML. */
export const PLAYER_LIBRARY_SCHEMA = 1;
export const MAX_SAVED_PLAYER_EXPORTS = 20;

export interface SavedPlayerExport {
  readonly id: string;
  readonly schemaVersion: typeof PLAYER_LIBRARY_SCHEMA;
  readonly savedAt: string;
  readonly dataset: PlayerDataset;
}
export interface SavedPlayerExportSummary {
  readonly id: string;
  readonly savedAt: string;
  readonly fileName: string;
  readonly playerCount: number;
  readonly attributeCount: number;
  readonly importedAt: string;
}

export function summarizeSavedExport(snapshot: SavedPlayerExport): SavedPlayerExportSummary {
  return {
    id: snapshot.id,
    savedAt: snapshot.savedAt,
    fileName: snapshot.dataset.fileName,
    importedAt: snapshot.dataset.importedAt,
    playerCount: snapshot.dataset.players.length,
    attributeCount: snapshot.dataset.attributeColumns.length
  };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Treat anything loaded from browser storage as potentially incompatible data. */
export function isSavedPlayerExport(value: unknown): value is SavedPlayerExport {
  if (!isObject(value) || value.schemaVersion !== PLAYER_LIBRARY_SCHEMA ||
      typeof value.id !== 'string' || !value.id ||
      typeof value.savedAt !== 'string' || !value.savedAt ||
      !isObject(value.dataset)) return false;
  const d = value.dataset;
  if (d.source !== 'game_export' || d.actualCaAvailable !== false ||
      d.potentialAbilityAvailable !== false ||
      typeof d.fileName !== 'string' || typeof d.importedAt !== 'string' ||
      !Array.isArray(d.players) || !d.players.length || d.players.length > 20000 ||
      !Array.isArray(d.attributeColumns) || !Array.isArray(d.warnings)) return false;
  return d.players.every((player: unknown) => {
    if (!isObject(player) || typeof player.id !== 'string' || typeof player.name !== 'string' ||
        player.source !== 'game_export' || player.verification !== 'provisional' ||
        !isObject(player.attributes)) return false;
    return Object.values(player.attributes).every(n => typeof n === 'number' &&
      Number.isInteger(n) && n >= 1 && n <= 20);
  });
}

export function makeSavedPlayerExport(dataset: PlayerDataset, id: string, savedAt: string): SavedPlayerExport {
  const record: SavedPlayerExport = { id, savedAt, schemaVersion: PLAYER_LIBRARY_SCHEMA, dataset };
  if (!isSavedPlayerExport(record)) throw new Error('Player export has an unsupported or invalid schema.');
  return record;
}

export function sameSavedPlayerExportSummary(a: SavedPlayerExportSummary, b: SavedPlayerExportSummary): boolean {
  return a.id === b.id && a.savedAt === b.savedAt && a.fileName === b.fileName &&
    a.importedAt === b.importedAt && a.playerCount === b.playerCount && a.attributeCount === b.attributeCount;
}

const exact = (value: unknown, keys: readonly string[]): value is Record<string,unknown> =>
  isObject(value) && Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value,key));
const bounded = (value: unknown, max: number): value is string =>
  typeof value === 'string' && value.trim().length > 0 && value.length <= max && !value.includes('\0');
const iso = (value: unknown): boolean => typeof value === 'string' &&
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}Z$/.test(value) &&
  Number.isFinite(Date.parse(value)) && new Date(value).toISOString() === value;
const count = (value: unknown, min: number, max: number): boolean =>
  typeof value === 'number' && Number.isInteger(value) && value >= min && value <= max;

/** Native boundary is narrower than historical browser validation: only provisional export facts. */
export function isNativePlayerExportSummary(value: unknown): value is SavedPlayerExportSummary {
  return exact(value,['id','savedAt','fileName','importedAt','playerCount','attributeCount']) &&
    bounded(value.id,128) && bounded(value.fileName,1024) && iso(value.savedAt) && iso(value.importedAt) &&
    count(value.playerCount,1,20000) && count(value.attributeCount,0,Object.keys(ATTRIBUTE_LABELS).length);
}

export function isNativePlayerExport(value: unknown): value is SavedPlayerExport {
  if (!exact(value,['id','schemaVersion','savedAt','dataset']) || !isSavedPlayerExport(value) ||
      !isNativePlayerExportSummary(summarizeSavedExport(value))) return false;
  const d=value.dataset;
  if (!exact(d,['fileName','importedAt','players','attributeColumns','warnings','source','actualCaAvailable','potentialAbilityAvailable']) ||
      d.warnings.length>32 || !d.warnings.every(w=>bounded(w,2048)) || new Set(d.attributeColumns).size!==d.attributeColumns.length ||
      !d.attributeColumns.every(k=>typeof k==='string' && Object.hasOwn(ATTRIBUTE_LABELS,k))) return false;
  const columns=new Set<string>(d.attributeColumns);
  const ids=new Set<string>();
  return d.players.every(p=> {
    if (!exact(p,['id','name','position','age','club','nationality','attributes','source','verification']) ||
        !bounded(p.id,128) || ids.has(p.id) || !bounded(p.name,4096) ||
        ![p.position,p.club,p.nationality].every(v=>v===null || bounded(v,4096)) ||
        !(p.age===null || count(p.age,14,60)) || !Object.keys(p.attributes).every(k=>columns.has(k))) return false;
    ids.add(p.id); return true;
  });
}
