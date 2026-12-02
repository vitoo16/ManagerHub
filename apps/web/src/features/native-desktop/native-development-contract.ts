import { ATTRIBUTE_LABELS } from '@managerhub/domain/player-import';
import { getRoleDutyProfile } from '@managerhub/domain/football-role-registry';
import type { DevelopmentScenario, PlayerExport } from '@managerhub/domain';
import type { DecodedSaveMode } from '@managerhub/domain/fm2013-offline';
import { POSITION_KEYS } from '../player-attribute-fields';
import type { DevelopmentAllocation, DevelopmentPair, DevelopmentResults, DevelopmentViewResult } from '../development-view-model';
import { exactKeys, integer, record, selectionId, signedId } from './native-contract';
import { validDisclosure, validSnapshot, type NativeAbilitySnapshot } from './native-ability-contract';

export interface NativeDevelopmentSource {
  readonly id: string; readonly uid: number; readonly mode: DecodedSaveMode;
  readonly sourceId: string; readonly build: string | null;
  readonly attributes: PlayerExport['attributes']; readonly positions: NonNullable<PlayerExport['positions']>;
  readonly leftFoot: number | null; readonly rightFoot: number | null;
  readonly ability?: NativeAbilitySnapshot; readonly draftCa?: boolean; readonly draftPa?: boolean;
}
const ratings = (value: unknown, keys: readonly string[], min: number) =>
  record(value) && Object.keys(value).length <= keys.length && Object.entries(value).every(([key, rating]) => keys.includes(key) && integer(rating, min, 20));
const nullable = (value: unknown, min: number, max: number) => value === null || integer(value, min, max);
const fail = () => new Error('Malformed native development response');

export function parseDevelopmentSource(value: unknown, id: string, uid: number, mode: DecodedSaveMode): NativeDevelopmentSource {
  const keys = ['id','uid','mode','sourceId','build','attributes','positions','leftFoot','rightFoot'];
  if (!record(value) || !exactKeys(value, mode === 'editor' ? [...keys,'ability','draftCa','draftPa'] : keys) ||
      !selectionId(id) || !signedId(uid) || value.id !== id || value.uid !== uid || value.mode !== mode ||
      typeof value.sourceId !== 'string' || !/^[a-f0-9]{64}$/.test(value.sourceId) ||
      !(value.build === null || typeof value.build === 'string' && value.build.length <= 128) ||
      !ratings(value.attributes, Object.keys(ATTRIBUTE_LABELS), 0) || !ratings(value.positions, POSITION_KEYS, 0) ||
      !nullable(value.leftFoot,0,20) || !nullable(value.rightFoot,0,20) ||
      (mode === 'editor' && (!validSnapshot(value.ability) || typeof value.draftCa !== 'boolean' || typeof value.draftPa !== 'boolean'))) throw fail();
  return value as unknown as NativeDevelopmentSource;
}
const fit = (v: unknown) => record(v) && exactKeys(v,['score','coverage']) && nullable(v.score,0,100) &&
  typeof v.coverage === 'number' && Number.isFinite(v.coverage) && v.coverage >= 0 && v.coverage <= 1 &&
  (v.score === null) === (v.coverage < 0.65);

function parseResult(value: unknown, scenario: DevelopmentScenario, source: NativeDevelopmentSource): DevelopmentViewResult {
  const editor = source.mode === 'editor';
  const keys = ['model','before','after','rows','rejected','familiarity','feasibility','changes'];
  const profile = getRoleDutyProfile('FM2013',scenario.target.roleId,scenario.target.position,scenario.target.duty);
  if (!profile || !record(value) || !exactKeys(value,editor ? [...keys,'editor'] : keys) ||
      value.model !== 'manual-role-what-if-v1' || value.feasibility !== 'not-evaluated' || !fit(value.before) || !fit(value.after) ||
      !Array.isArray(value.rows) || value.rows.length !== Object.keys(profile.demands).length ||
      !Array.isArray(value.rejected) || value.rejected.length > 49 || !value.rejected.every(key => typeof key === 'string' && Object.hasOwn(scenario.overrides,key)) ||
      !nullable(value.familiarity,0,20) || value.familiarity !== (source.positions[scenario.target.position] ?? null)) throw fail();
  const rejected = value.rejected as string[];
  const expectedRejected = Object.entries(scenario.overrides).filter(([key, proposed]) => {
    const current = source.attributes[key as keyof typeof ATTRIBUTE_LABELS];
    return !Object.hasOwn(profile.demands,key) || scenario.locked.includes(key as keyof typeof ATTRIBUTE_LABELS) ||
      !integer(current,1,20) || !integer(proposed,1,20) || proposed < current!;
  }).map(([key]) => key).sort();
  if (JSON.stringify([...rejected].sort()) !== JSON.stringify(expectedRejected)) throw fail();
  const seen = new Set<string>();
  const rows = value.rows.map(row => {
    const rowKeys = ['key','current','proposed','change','weight','gap','priority','initialPriority','locked'];
    if (!record(row) || !exactKeys(row,editor && Object.hasOwn(row,'rcaWeight') ? [...rowKeys,'rcaWeight'] : rowKeys) ||
        typeof row.key !== 'string' || seen.has(row.key) || !Object.hasOwn(profile.demands,row.key) ||
        row.weight !== profile.demands[row.key as keyof typeof profile.demands] ||
        !nullable(row.current,1,20) || !nullable(row.proposed,1,20) || !nullable(row.change,0,19) ||
        !nullable(row.gap,0,19) || !nullable(row.priority,0,190) || !nullable(row.initialPriority,0,190) ||
        row.locked !== scenario.locked.includes(row.key as keyof typeof ATTRIBUTE_LABELS) ||
        (Object.hasOwn(row,'rcaWeight') && (typeof row.rcaWeight !== 'number' || !Number.isFinite(row.rcaWeight) || row.rcaWeight < 0 || row.rcaWeight > 10))) throw fail();
    const key = row.key as keyof typeof ATTRIBUTE_LABELS;
    const sourceValue = source.attributes[key];
    const current = integer(sourceValue,1,20) ? sourceValue! : null;
    const requested = scenario.overrides[key];
    const proposed = current === null || requested === undefined || rejected.includes(key) ? current : requested;
    if (row.current !== current || row.proposed !== proposed ||
        row.change !== (current === null || proposed === null ? null : proposed-current) ||
        row.gap !== (proposed === null ? null : Math.max(0,scenario.benchmark-proposed)) ||
        row.priority !== (proposed === null ? null : Math.max(0,scenario.benchmark-proposed)*Number(row.weight)) ||
        row.initialPriority !== (current === null ? null : Math.max(0,scenario.benchmark-current)*Number(row.weight))) throw fail();
    seen.add(row.key);
    return { ...row, rcaWeight: row.rcaWeight ?? null } as DevelopmentViewResult['rows'][number];
  });
  const coverage=rows.reduce((sum,row)=>sum+(row.current===null?0:row.weight),0)/rows.reduce((sum,row)=>sum+row.weight,0);
  if (value.changes !== rows.filter(row => (row.change ?? 0)>0).length ||
      rows.some((row,index)=>index>0 && ((rows[index-1]!.initialPriority??-1)<(row.initialPriority??-1) ||
        rows[index-1]!.initialPriority===row.initialPriority && rows[index-1]!.key.localeCompare(row.key,'en')>0)) ||
      (value.before as {coverage:number}).coverage!==coverage || (value.after as {coverage:number}).coverage!==coverage) throw fail();
  const advisory = value.editor;
  if (editor && (!record(advisory) || !exactKeys(advisory,['rcaBefore','rcaAfter','advisoryRcaBefore','advisoryRcaAfter','advisoryRcaDelta','advisoryExceedsPa']) ||
      !validDisclosure(advisory.rcaBefore,scenario.target.position) || !validDisclosure(advisory.rcaAfter,scenario.target.position) ||
      !nullable(advisory.advisoryRcaBefore,1,200) || !nullable(advisory.advisoryRcaAfter,1,200) ||
      !nullable(advisory.advisoryRcaDelta,-199,199) || typeof advisory.advisoryExceedsPa !== 'boolean' ||
      (advisory.rcaBefore.status==='evaluated')!==(advisory.advisoryRcaBefore!==null) ||
      (advisory.rcaAfter.status==='evaluated')!==(advisory.advisoryRcaAfter!==null) ||
      advisory.advisoryRcaDelta!==(advisory.advisoryRcaBefore===null||advisory.advisoryRcaAfter===null?null:Number(advisory.advisoryRcaAfter)-Number(advisory.advisoryRcaBefore)) ||
      advisory.advisoryExceedsPa!==(advisory.advisoryRcaAfter!==null && source.ability?.pa!=null && Number(advisory.advisoryRcaAfter)>source.ability.pa))) throw fail();
  return { ...value, rows, ...(editor ? advisory as object : {rcaBefore:null,rcaAfter:null,advisoryRcaBefore:null,advisoryRcaAfter:null,advisoryRcaDelta:null,advisoryExceedsPa:false}) } as unknown as DevelopmentViewResult;
}

export function parseDevelopment(value: unknown, source: NativeDevelopmentSource, pair: DevelopmentPair, request: {scenario: DevelopmentScenario; points: number} | null) {
  if (!record(value) || !exactKeys(value,['id','uid','mode','results','allocation']) ||
      value.id !== source.id || value.uid !== source.uid || value.mode !== source.mode || !Array.isArray(value.results) || value.results.length !== 2) throw fail();
  const results: DevelopmentResults = { A:parseResult(value.results[0],pair.A,source), B:parseResult(value.results[1],pair.B,source) };
  if (!request) {
    if (value.allocation !== null) throw fail();
    return {results, allocation:null};
  }
  const plan = value.allocation;
  if (!record(plan) || !exactKeys(plan,['scenario','changes','used','unused']) || !integer(plan.used,0,request.points) ||
      !integer(plan.unused,0,request.points) || Number(plan.used)+Number(plan.unused)!==request.points || !Array.isArray(plan.changes) || plan.changes.length>40 ||
      !record(plan.scenario) || !exactKeys(plan.scenario,['target','benchmark','overrides','locked'])) throw fail();
  const scenario = request.scenario;
  const next = plan.scenario;
  if (!record(next.target) || !exactKeys(next.target,['roleId','position','duty']) ||
      next.target.roleId!==scenario.target.roleId || next.target.position!==scenario.target.position || next.target.duty!==scenario.target.duty ||
      next.benchmark!==scenario.benchmark || JSON.stringify(next.locked)!==JSON.stringify(scenario.locked) || !record(next.overrides)) throw fail();
  const expected = {...scenario.overrides};
  const allowed = getRoleDutyProfile('FM2013',scenario.target.roleId,scenario.target.position,scenario.target.duty)?.demands;
  const seen = new Set(); let units=0;
  for (const change of plan.changes) {
    if (!record(change) || !exactKeys(change,['key','before','after']) || typeof change.key!=='string' || seen.has(change.key) ||
        !allowed || !Object.hasOwn(allowed,change.key) || scenario.locked.includes(change.key as keyof typeof ATTRIBUTE_LABELS) ||
        !integer(change.before,1,20) || !integer(change.after,Number(change.before)+1,scenario.benchmark)) throw fail();
    const key = change.key as keyof typeof ATTRIBUTE_LABELS;
    if (change.before !== (scenario.overrides[key] ?? source.attributes[key])) throw fail();
    expected[key]=Number(change.after); units+=Number(change.after)-Number(change.before); seen.add(key);
  }
  if (units!==plan.used || !exactKeys(next.overrides,Object.keys(expected)) ||
      Object.entries(expected).some(([key,v]) => (next.overrides as Record<string,unknown>)[key]!==v)) throw fail();
  return {results, allocation:plan as unknown as DevelopmentAllocation};
}
