import { decodeFootballWorkbench, encodeFootballWorkbench,
  type FootballWorkbenchBinding, type SquadPlanConfig, type SquadPlanKey, type SquadSolution,
  type WorkbenchKind, type WorkbenchRecord } from '@managerhub/domain';
import { localContentSha256, localTextSha256 } from '@managerhub/domain/local-content-hash';
import { invoke } from '@tauri-apps/api/core';
import { retryNativeRead } from './native-transport';
import type { NativeSourceSelection } from './native-contract';

export interface NativeWorkbenchBinding {
  readonly selected: NativeSourceSelection;
  readonly plan: SquadPlanConfig;
  readonly active: SquadPlanKey;
  readonly solution: SquadSolution;
}
export interface NativeWorkbenchSnapshot<K extends WorkbenchKind> {
  readonly binding: FootballWorkbenchBinding;
  readonly records: readonly WorkbenchRecord<K>[];
  readonly token: string | null;
  readonly raw: string | null;
}
const digest = /^[a-f0-9]{64}$/u;
const exact = (v: unknown, keys: readonly string[]): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v) &&
  Object.keys(v).length === keys.length && keys.every(k => Object.hasOwn(v, k));

export async function parseNativeWorkbench<K extends WorkbenchKind>(value: unknown, context: NativeWorkbenchBinding, kind: K): Promise<NativeWorkbenchSnapshot<K>> {
  const {selected, active, solution} = context;
  const club = selected.context.managedClub?.uid;
  const expectedScope = await localContentSha256(['managerhub.native-workbench.scope.v1',selected.source.sha256,club,active], 256);
  const expected = new Map(solution.lineup.map(row => [row.slot.id,row.playerId]));
  if(club == null || !solution.complete || expected.size !== 11 ||
    !exact(value,['id','scope','revision','starterIds','lineup','leaderIds','raw','token']) ||
    value.id !== selected.id || value.scope !== expectedScope || typeof value.revision !== 'string' || !digest.test(value.revision) ||
    !exact(value.lineup,[...expected.keys()]) || ![...expected].every(([slot,player]) => (value.lineup as Record<string,unknown>)[slot] === player) ||
    !Array.isArray(value.starterIds) || value.starterIds.length !== 11 || new Set(value.starterIds).size !== 11 ||
    ![...expected.values()].every(id => (value.starterIds as unknown[]).includes(id)) ||
    !Array.isArray(value.leaderIds) || new Set(value.leaderIds).size !== value.leaderIds.length ||
    !value.leaderIds.every(id => typeof id === 'string' && (value.starterIds as unknown[]).includes(id))) throw new Error('invalid_native_workbench');
  const binding: FootballWorkbenchBinding = {scope:expectedScope, revision:value.revision, starterIds:new Set(value.starterIds as string[]), leaderIds:new Set(value.leaderIds as string[])};
  let token: string | null = null;
  if(value.raw !== null) {
    if(typeof value.raw !== 'string' || !value.raw.length || value.raw.length > 96_000) throw new Error('invalid_native_workbench');
    token = await localTextSha256(value.raw,288_000);
  }
  if(value.token !== token) throw new Error('invalid_native_workbench');
  return {binding,records:decodeFootballWorkbench(value.raw as string|null,kind,binding),token,raw:value.raw as string|null};
}
const requestFor = (context: NativeWorkbenchBinding, kind: WorkbenchKind) =>
  ({kind,active:context.active,plan:context.plan});

export async function readNativeWorkbench<K extends WorkbenchKind>(context: NativeWorkbenchBinding, kind: K, current: () => boolean) {
  const result = await retryNativeRead(() => invoke<unknown>('read_native_workbench',{id:context.selected.id,request:requestFor(context,kind)}),current);
  return parseNativeWorkbench(result,context,kind);
}
/** Explicit migration proof; bind it to the same native read and selected career. */
export async function readLegacyWorkbenchBinding<K extends WorkbenchKind>(context: NativeWorkbenchBinding, kind: K,
  previous: NativeWorkbenchSnapshot<K>, current: () => boolean): Promise<FootballWorkbenchBinding> {
  const result = await retryNativeRead(() => invoke<unknown>('read_native_workbench_legacy_binding',
    {id:context.selected.id,request:requestFor(context,kind)}),current);
  const club = context.selected.context.managedClub?.uid;
  const scope = await localContentSha256(['decoded_save',context.selected.source.sha256,club,context.active],256);
  if (club == null || !exact(result,['id','scope','revision','legacyScope','legacyRevision']) ||
    result.id !== context.selected.id || result.scope !== previous.binding.scope || result.revision !== previous.binding.revision ||
    result.legacyScope !== scope || typeof result.legacyRevision !== 'string' || !digest.test(result.legacyRevision))
    throw new Error('invalid_native_workbench_legacy_binding');
  return {...previous.binding,scope,revision:result.legacyRevision};
}
type Change<K extends WorkbenchKind> = {action:'save';recordId:string;savedAt:string;value:WorkbenchRecord<K>['value']} | {action:'remove';recordId:string} | {action:'import';archive:string} | {action:'import_legacy';archive:string;expectedLegacyRevision:string};

export async function changeNativeWorkbench<K extends WorkbenchKind>(context: NativeWorkbenchBinding, kind: K,
  previous: NativeWorkbenchSnapshot<K>, change: Change<K>, expected: readonly WorkbenchRecord<K>[], current: () => boolean) {
  const result = await retryNativeRead(() => invoke<unknown>('change_native_workbench',{id:context.selected.id,request:requestFor(context,kind),
    expectedRevision:previous.binding.revision,expectedToken:previous.token,change}),current);
  const next = await parseNativeWorkbench(result,context,kind);
  if (next.binding.revision !== previous.binding.revision || next.token === null ||
    encodeFootballWorkbench(next.records,kind,next.binding) !== encodeFootballWorkbench(expected,kind,previous.binding)) throw new Error('invalid_native_workbench_ack');
  return next;
}
