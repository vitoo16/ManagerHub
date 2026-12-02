import { FORMATIONS, type FormationId, type LineupSlot, type SquadSolution } from '@managerhub/domain/squad-optimizer';
import type { SquadPlanConfig, SquadPlans, SquadScenarioComparison } from '@managerhub/domain';
import { exactKeys, integer, record, signedId, text, type NativeSourceSelection } from './native-contract';

export interface NativeSquad {
  readonly total: number;
  readonly unknownPositions: number;
  readonly solutions: Readonly<Record<'A' | 'B', SquadSolution>>;
  readonly comparison: SquadScenarioComparison;
}
export interface RosterChoice {
  readonly playerId: string;
  readonly name: string;
  readonly position: string;
  readonly score: number | null;
  readonly coverage: number | null;
}
export interface NativeSquadCandidates {
  readonly records: readonly RosterChoice[];
  readonly total: number;
}

function matchesContext(value: Record<string, unknown>, selected: NativeSourceSelection) {
  return value.id === selected.id && value.mode === selected.context.mode &&
    value.clubUid === (selected.context.managedClub?.uid ?? null);
}
function maxRoster(selected: NativeSourceSelection) {
  return selected.context.managedClub?.playerCount ?? selected.source.database.counts.players;
}
export function validPlayerId(value: unknown, selected: NativeSourceSelection): value is string {
  if (!text(value, 24) || !value.startsWith(selected.source.sha256.slice(0,12) + ':')) return false;
  const uid = value.slice(13);
  return /^-?(0|[1-9]\d*)$/u.test(uid) && signedId(Number(uid)) && String(Number(uid)) === uid;
}
export function sameSlot(value: unknown, slot: LineupSlot) {
  return record(value) && exactKeys(value, ['id','label','position','roleId','row','column']) &&
    Object.entries(slot).every(([key, expected]) => value[key] === expected);
}
function fit(value: unknown): value is number { return integer(value,0,100); }
function coverage(value: unknown): value is number { return typeof value === 'number' && Number.isFinite(value) && value >= .65 && value <= 1; }
export function validAssignment(value:unknown,selected:NativeSourceSelection,slot:LineupSlot):value is SquadSolution['lineup'][number] {
  return record(value)&&exactKeys(value,['slot','playerId','name','roleScore','coverage'])&&sameSlot(value.slot,slot)&&
    validPlayerId(value.playerId,selected)&&text(value.name,1024)&&fit(value.roleScore)&&coverage(value.coverage);
}
export function validSolution(value: unknown, selected: NativeSourceSelection, plan: SquadPlanConfig, total: number): value is SquadSolution {
  if (!record(value) || !exactKeys(value,['formation','complete','lineup','diagnostics','averageRoleScore','reason','model']) ||
    value.formation !== plan.formation || value.model !== 'role-fit-heuristic-v1' || typeof value.complete !== 'boolean' ||
    !Array.isArray(value.lineup) || !Array.isArray(value.diagnostics)) return false;
  const slots = FORMATIONS[plan.formation];
  if (value.diagnostics.length !== slots.length || !value.diagnostics.every((entry,i) =>
    record(entry) && exactKeys(entry,['slot','eligibleCandidates','scoredCandidates']) &&
    sameSlot(entry.slot, slots[i]!) && integer(entry.eligibleCandidates,0,total) &&
    integer(entry.scoredCandidates,0,entry.eligibleCandidates as number))) return false;
  if (!value.complete) return value.lineup.length === 0 && value.averageRoleScore === null && text(value.reason,2048) && !!value.reason;
  const ids = new Set<string>();
  let sum = 0;
  if (value.lineup.length !== slots.length || !value.lineup.every((entry,i) => {
    if (!validAssignment(entry,selected,slots[i]!) || ids.has(entry.playerId) ||
      plan.excludedPlayerIds.includes(entry.playerId) ||
      (plan.lockedSlots[slots[i]!.id] !== undefined && plan.lockedSlots[slots[i]!.id] !== entry.playerId)) return false;
    ids.add(entry.playerId); sum += entry.roleScore; return true;
  })) return false;
  return Object.keys(plan.lockedSlots).every(id => slots.some(slot => slot.id === id)) &&
    value.reason === null && value.averageRoleScore === Math.round(sum / slots.length * 10) / 10;
}
export function parseNativeSquad(value: unknown, selected: NativeSourceSelection, plans: SquadPlans): NativeSquad {
  if (!record(value) || !exactKeys(value,['id','clubUid','mode','total','unknownPositions','solutions','comparison']) ||
    !matchesContext(value,selected) || value.total !== maxRoster(selected) ||
    !integer(value.total,0,2_000_000) || !integer(value.unknownPositions,0,value.total) ||
    !Array.isArray(value.solutions) || value.solutions.length !== 2 ||
    !validSolution(value.solutions[0],selected,plans.A,value.total) ||
    !validSolution(value.solutions[1],selected,plans.B,value.total)) throw new Error('Malformed native squad solution');
  const [a,b]=value.solutions;
  const comparison=value.comparison;
  const comparable=a.complete && b.complete && a.formation===b.formation;
  if (!record(comparison) || !exactKeys(comparison,['comparable','changedSlots','changedPlayers','roleFitDelta','explanation']) ||
      comparison.comparable!==comparable || !text(comparison.explanation,256) ||
      (comparable ? !integer(comparison.changedSlots,0,11) || !integer(comparison.changedPlayers,0,11) ||
        typeof comparison.roleFitDelta!=='number' || !Number.isFinite(comparison.roleFitDelta) || Math.abs(comparison.roleFitDelta)>100
        : comparison.changedSlots!==null || comparison.changedPlayers!==null || comparison.roleFitDelta!==null)) {
    throw new Error('Malformed native squad comparison');
  }
  return {total:value.total,unknownPositions:value.unknownPositions,solutions:{A:a,B:b},comparison:comparison as unknown as SquadScenarioComparison};
}
export function parseNativeSquadCandidates(value: unknown, selected: NativeSourceSelection, formation: FormationId,
  slotId: string | null, search: string): NativeSquadCandidates {
  if (!record(value) || !exactKeys(value,['id','clubUid','mode','formation','slotId','search','records','total']) ||
    !matchesContext(value,selected) || value.formation !== formation || value.slotId !== slotId || value.search !== search ||
    !integer(value.total,0,maxRoster(selected)) || !Array.isArray(value.records) || value.records.length !== Math.min(60,value.total)) {
    throw new Error('Malformed native squad candidates');
  }
  const ids = new Set<string>();
  const records: RosterChoice[] = [];
  for (const row of value.records) {
    if (!record(row) || !exactKeys(row,['playerId','name','position','score','coverage']) ||
      !validPlayerId(row.playerId,selected) || ids.has(row.playerId) || !text(row.name,1024) ||
      !text(row.position,128) || (slotId === null ? row.score !== null || row.coverage !== null : !fit(row.score) || !coverage(row.coverage))) {
      throw new Error('Malformed native squad candidate');
    }
    const choice = row as unknown as RosterChoice;
    if (records.length && (records.at(-1)!.score ?? 0) < (choice.score ?? 0)) throw new Error('Unordered native squad candidates');
    ids.add(choice.playerId); records.push(choice);
  }
  return {total:value.total,records};
}

/** Validate exact canonical Rust echo, independent of object property order. */
export function validateNativeSquadPlansResponse(value:unknown, selected:NativeSourceSelection, plans:SquadPlans):void {
  function matchesPlan(value:unknown,plan:SquadPlanConfig):boolean {
    return record(value)&&exactKeys(value,['formation','lockedSlots','excludedPlayerIds'])&&value.formation===plan.formation&&
      record(value.lockedSlots)&&exactKeys(value.lockedSlots,Object.keys(plan.lockedSlots))&&
      Object.entries(value.lockedSlots).every(([slot,id])=>id===plan.lockedSlots[slot])&&
      Array.isArray(value.excludedPlayerIds)&&value.excludedPlayerIds.length===plan.excludedPlayerIds.length&&
      value.excludedPlayerIds.every((id,i)=>id===plan.excludedPlayerIds[i]);
  }
  if(!record(value)||!exactKeys(value,['id','clubUid','mode','plans'])||!matchesContext(value,selected)||
    !Array.isArray(value.plans)||value.plans.length!==2||!matchesPlan(value.plans[0],plans.A)||!matchesPlan(value.plans[1],plans.B)) {
      throw new Error('Malformed native plan validation response');
  }
}
