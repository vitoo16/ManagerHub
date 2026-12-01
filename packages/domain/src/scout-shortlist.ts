import { encodeCsv, rosterReportFilename } from './csv';
import { analyzeRoles } from './player-analysis';
import type { PlayerDataset, PlayerExport } from './player-import';
import { squadDatasetSha256 } from './squad-plan-library';

export const SCOUT_SHORTLIST_SCHEMA = 'managerhub.scout-shortlist.v1' as const;
export const SCOUT_SHORTLIST_STORAGE_PREFIX = 'mh.scout-shortlist.v1:';
export const MAX_SCOUT_SHORTLIST_PLAYERS = 50;
const MAX_SHORTLIST_JSON = 5000;

export interface SavedScoutShortlist {
  readonly schema: typeof SCOUT_SHORTLIST_SCHEMA;
  readonly rosterSha256: string;
  readonly savedAt: string;
  readonly playerIds: readonly string[];
}

function plainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value) &&
    (Object.getPrototypeOf(value) === Object.prototype || Object.getPrototypeOf(value) === null);
}

function exactKeys(value: unknown, keys: readonly string[]): value is Record<string, unknown> {
  return plainObject(value) && Reflect.ownKeys(value).length === keys.length &&
    keys.every(key => Object.hasOwn(value, key));
}

function isSupportedShortlistSource(dataset: PlayerDataset): boolean {
  if (dataset.source === 'game_export') {
    return dataset.actualCaAvailable === false && dataset.potentialAbilityAvailable === false;
  }
  if (dataset.source === 'decoded_save') {
    return typeof dataset.saveId === 'string' && /^[a-f0-9]{64}$/u.test(dataset.saveId);
  }
  return false;
}

export function validateScoutShortlistIds(value: unknown, dataset: PlayerDataset): string[] {
  if (!Array.isArray(value) || value.length > MAX_SCOUT_SHORTLIST_PLAYERS ||
    !isSupportedShortlistSource(dataset)) throw new Error('invalid_shortlist');
  const roster = new Set(dataset.players.map(player => player.id));
  if (roster.size !== dataset.players.length || roster.size === 0) throw new Error('invalid_roster');
  const seen = new Set<string>();
  for (const id of value) {
    if (typeof id !== 'string' || !roster.has(id) || seen.has(id)) throw new Error('invalid_shortlist');
    seen.add(id);
  }
  return [...seen];
}

export async function scoutShortlistStorageKey(dataset: PlayerDataset): Promise<string> {
  return SCOUT_SHORTLIST_STORAGE_PREFIX + await squadDatasetSha256(dataset);
}

/** Only the roster hash and local row IDs are stored; never player names/attributes. */
export async function createSavedScoutShortlist(
  dataset: PlayerDataset, playerIds: readonly string[], savedAt = new Date().toISOString()
): Promise<SavedScoutShortlist> {
  const ids = validateScoutShortlistIds(playerIds, dataset);
  return createBoundScoutShortlist(await squadDatasetSha256(dataset),ids,savedAt);
}
export function createBoundScoutShortlist(digest:string,ids:readonly string[],savedAt=new Date().toISOString()):SavedScoutShortlist {
  if(!/^[a-f0-9]{64}$/u.test(digest)||ids.length>MAX_SCOUT_SHORTLIST_PLAYERS||new Set(ids).size!==ids.length||ids.some(id=>typeof id!=='string'))throw new Error('invalid_shortlist');
  if (!Number.isFinite(Date.parse(savedAt)) || new Date(savedAt).toISOString() !== savedAt) {
    throw new Error('invalid_shortlist_time');
  }
  const record: SavedScoutShortlist = {
    schema: SCOUT_SHORTLIST_SCHEMA,
    rosterSha256: digest,
    savedAt,
    playerIds: ids
  };
  if (JSON.stringify(record).length > MAX_SHORTLIST_JSON) throw new Error('invalid_shortlist');
  return record;
}

export async function restoreSavedScoutShortlist(
  raw: string, dataset: PlayerDataset
): Promise<SavedScoutShortlist> {
  const value=parseBoundScoutShortlist(raw,await squadDatasetSha256(dataset));
  return {...value,playerIds:validateScoutShortlistIds(value.playerIds,dataset)};
}
export function parseBoundScoutShortlist(raw:string,digest:string):SavedScoutShortlist {
  if (!raw || raw.length > MAX_SHORTLIST_JSON) throw new Error('invalid_shortlist');
  const value: unknown = JSON.parse(raw);
  if (!exactKeys(value, ['schema', 'rosterSha256', 'savedAt', 'playerIds']) ||
    value.schema !== SCOUT_SHORTLIST_SCHEMA ||
    typeof value.rosterSha256 !== 'string' || !/^[a-f0-9]{64}$/u.test(value.rosterSha256) ||
    typeof value.savedAt !== 'string' || value.savedAt.length > 40 ||
    !Number.isFinite(Date.parse(value.savedAt)) || new Date(value.savedAt).toISOString() !== value.savedAt) {
    throw new Error('invalid_shortlist');
  }
  if (digest !== value.rosterSha256) throw new Error('different_player_export');
  if(!Array.isArray(value.playerIds))throw new Error('invalid_shortlist');
  return createBoundScoutShortlist(digest,value.playerIds,value.savedAt);
}



/** Format only observed identity and role-fit results; no hidden CA/PA. */
export interface ScoutCsvRow {
  player: Pick<PlayerExport,'name'|'position'|'club'|'age'>;
  bestRole: {title:string;score:number|null;coverage:number}|null;
}
export function formatScoutShortlistCsv(rows:readonly ScoutCsvRow[],source:{kind:'game_export'|'decoded_save';edition?:string;build?:string;mode?:string}):string{
  const sourceLabel=source.kind==='decoded_save'
    ? `decoded_save (${source.edition??'FM2013'}${source.build?' '+source.build:''} · ${source.mode??'realism'})`
    : 'game_export (provisional)';
  const interpretation=source.kind==='decoded_save'
    ? 'Visible attributes decoded offline from .fm save; role-fit heuristic only. CA/PA and hidden attributes are never exported here.'
    : 'Observed exported attributes only; not verified CA/PA, transfer value or a signing recommendation.';
  return encodeCsv([
    ['Player','Position','Club','Age','Best observed role (heuristic)','Role fit / 100 (heuristic)','Attribute coverage (%)','Source','Interpretation'],
    ...rows.map(({player,bestRole})=>[player.name,player.position??'',player.club??'',player.age??'',bestRole?.title??'',bestRole?.score??'',
      bestRole?Math.round(bestRole.coverage*100):'',sourceLabel,interpretation])
  ]);
}
export function createScoutShortlistCsv(dataset:PlayerDataset,playerIds:readonly string[]):string{
  const ids=validateScoutShortlistIds(playerIds,dataset);
  const byId=new Map(dataset.players.map(p=>[p.id,p] as const));
  return formatScoutShortlistCsv(ids.map(id=>{
    const player=byId.get(id)!;
    return {player,bestRole:analyzeRoles(player).find(role=>role.score!==null)??null};
  }),{kind:dataset.source,edition:dataset.saveEdition??'FM2013',build:dataset.saveBuild??'',mode:dataset.saveMode??'realism'});
}

export function scoutShortlistFilename(fileName: string): string {
  return rosterReportFilename(fileName, 'shortlist');
}
