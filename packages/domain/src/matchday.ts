import { hasExactKeys } from './local-record-validation';
import type { PlayerExport } from './player-import';
import { optimizeSquad, resolveSquadLineup, type SquadSolution } from './squad-optimizer';
import { compareSquadScenarios, resolvePlanLineup, type SquadPlanConfig } from './squad-scenarios';

export const MAX_MATCHDAY_ABSENCES = 3;
export type ContingencyStrategy = 'preserve-slots' | 'reorganize';

export interface ContingencyAssumptions {
  readonly absentIds: readonly string[];
  readonly strategy: ContingencyStrategy;
}

export function isContingencyAssumptions(value: unknown, starterIds?: ReadonlySet<string>): value is ContingencyAssumptions {
  return hasExactKeys(value, ['absentIds', 'strategy']) && Array.isArray(value.absentIds) &&
    value.absentIds.length <= MAX_MATCHDAY_ABSENCES && new Set(value.absentIds).size === value.absentIds.length &&
    value.absentIds.every(id => typeof id === 'string' && id.length > 0 && id.length <= 2048 && (!starterIds || starterIds.has(id))) &&
    (value.strategy === 'preserve-slots' || value.strategy === 'reorganize');
}

/** Manual absence hypotheses, not automatic injury or match fitness inference. */
export function buildMatchdayContingency(roster: readonly PlayerExport[], plan: SquadPlanConfig,
  baseline: SquadSolution | null, absentIds: readonly string[], strategy: ContingencyStrategy) {
  const lineup = resolvePlanLineup(roster, plan, baseline);
  const absent = new Set(absentIds);
  if (!baseline || !lineup || absent.size === 0 ||
      !isContingencyAssumptions({ absentIds, strategy }, new Set(lineup.map(entry => entry.player.id)))) return null;
  const excluded = new Set([...plan.excludedPlayerIds, ...absent]);
  // Keep unaffected manual instructions in both modes. In the direct replacement
  // mode also hold every unaffected starting slot while matching the replacements.
  const locks = strategy === 'preserve-slots'
    ? lineup.map(({ assignment, player }) => [assignment.slot.id, player.id] as const)
    : Object.entries(plan.lockedSlots);
  const solution = optimizeSquad(roster, plan.formation, {
    lockedSlots: Object.fromEntries(locks.filter(([, id]) => !excluded.has(id))),
    excludedPlayerIds: [...excluded]
  });
  const originals = new Set(lineup.map(entry => entry.player.id));
  return {
    solution, comparison: compareSquadScenarios(baseline, solution),
    absent: lineup.filter(entry => absent.has(entry.player.id)).map(entry => entry.assignment),
    incoming: solution.lineup.filter(entry => !originals.has(entry.playerId)),
    releasedPins: Object.keys(plan.lockedSlots).filter(slotId => absent.has(plan.lockedSlots[slotId]!))
  };
}

function observedAttribute(value: number | undefined): number | null {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 20 ? value : null;
}

/** Transparent ranking by visible leadership, then teamwork; no invented hierarchy or morale. */
export function buildLeadershipCandidates(roster: readonly PlayerExport[], solution: SquadSolution | null) {
  const lineup = resolveSquadLineup(roster, solution);
  if (!lineup) return null;
  const rows = lineup.map(({ assignment, player }) => ({
    id: player.id, name: player.name, slot: assignment.slot.label, age: player.age,
    leadership: observedAttribute(player.attributes.leadership), teamwork: observedAttribute(player.attributes.teamwork)
  }));
  const candidates = rows.filter(row => row.leadership !== null && row.teamwork !== null).sort((a, b) =>
    b.leadership! - a.leadership! || b.teamwork! - a.teamwork! || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  return { rows, candidates, missing: rows.length - candidates.length };
}

export const OPPONENT_LIMIT = 24;
export interface OpponentClub { uid: number; fullName: string; shortName: string; playerCount: number }

/** Deterministic bounded name search, identical for browser and native sources. */
export function searchOpponentClubs(clubs: readonly OpponentClub[], managed: number, query: string): OpponentClub[] {
  const needle=query.trim().toLowerCase();
  if ([...needle].length < 2 || [...query].length > 128) return [];
  const matches: OpponentClub[]=[];
  for (const {uid,fullName,shortName,playerCount} of clubs) {
    if (uid===managed || playerCount===0 || ![fullName,shortName].some(name=>name.toLowerCase().includes(needle))) continue;
    matches.push({uid,fullName,shortName,playerCount});
    matches.sort((a,b)=>a.uid-b.uid);
    if(matches.length>OPPONENT_LIMIT)matches.pop();
  }
  return matches;
}
