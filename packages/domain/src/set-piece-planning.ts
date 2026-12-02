import type { PlayerExport } from './player-import';
import { scoreRole, type RoleProfile } from './player-analysis';
import { resolveSquadLineup, type SquadSolution } from './squad-optimizer';

import catalogue from './set-piece-roles.json' with { type: 'json' };

export type SetPieceRoutine = keyof typeof catalogue.routines;
const specialistRole = (id: keyof typeof catalogue.roles): RoleProfile => {
  const {title, demands} = catalogue.roles[id];
  return {id,title,slot:'SP',demands:Object.fromEntries(demands)};
};
const routine = (id: SetPieceRoutine) => {
  const {label,roles}=catalogue.routines[id];
  return {label,roles:roles.map(role=>specialistRole(role as keyof typeof catalogue.roles))};
};
export const SET_PIECE_ROUTINES = {
  'corner-attack':routine('corner-attack'),
  'free-kick-attack':routine('free-kick-attack'),
  'throw-in-attack':routine('throw-in-attack'),
  'corner-defend':routine('corner-defend'),
  'free-kick-defend':routine('free-kick-defend'),
  'throw-in-defend':routine('throw-in-defend')
} satisfies Record<SetPieceRoutine,ReturnType<typeof routine>>;

export type SetPiecePlan = NonNullable<ReturnType<typeof planSetPieceRoles>>;

type Candidate = { readonly playerId: string; readonly name: string; readonly score: number;
  readonly evidence: ReturnType<typeof scoreRole>['evidence'] };

export function planSetPieceRoles(roster: readonly PlayerExport[], solution: SquadSolution | null,
  routine: SetPieceRoutine, preferences: Readonly<Record<string, string>> = {}) {
  const lineup = resolveSquadLineup(roster, solution);
  if (!lineup) return null;
  const roles = SET_PIECE_ROUTINES[routine].roles.map(role => {
    const candidates: Candidate[] = [];
    for (const { assignment, player } of lineup) {
      if (assignment.slot.position === 'GK') continue;
      const fit = scoreRole(player, role);
      if (fit.score === null || fit.coverage !== 1) continue;
      candidates.push({ playerId: player.id, name: player.name, score: fit.score, evidence: fit.evidence });
    }
    candidates.sort((a, b) => b.score - a.score || a.playerId.localeCompare(b.playerId, 'en'));
    return { role, candidates };
  });
  // Reserve explicit selections so automatic assignments cannot silently displace them.
  const reserved = new Map(roles.flatMap(({ role, candidates }) => {
    const preferred = preferences[role.id];
    return preferred && candidates.some(candidate => candidate.playerId === preferred) ? [[preferred, role.id] as const] : [];
  }));
  // Three specialist assignments, maximizing filled roles first and then total observed fit.
  let best: (Candidate | null)[] = [];
  let bestFilled = -1;
  let bestScore = -1;
  function visit(index: number, assigned: (Candidate | null)[], used: Set<string>, filled: number, score: number) {
    if (index === roles.length) {
      if (filled > bestFilled || (filled === bestFilled && score > bestScore)) {
        best = assigned.slice(); bestFilled = filled; bestScore = score;
      }
      return;
    }
    const { role, candidates } = roles[index]!;
    const preferred = preferences[role.id];
    for (const candidate of candidates) {
      if (used.has(candidate.playerId) || (preferred && candidate.playerId !== preferred) ||
        (reserved.has(candidate.playerId) && reserved.get(candidate.playerId) !== role.id)) continue;
      used.add(candidate.playerId); assigned.push(candidate);
      visit(index + 1, assigned, used, filled + 1, score + candidate.score);
      assigned.pop(); used.delete(candidate.playerId);
    }
    assigned.push(null); visit(index + 1, assigned, used, filled, score); assigned.pop();
  }
  visit(0, [], new Set(), 0, 0);
  return { complete: bestFilled === roles.length, roles: roles.map((entry, i) => ({ ...entry, assignment: best[i] ?? null })) };
}
