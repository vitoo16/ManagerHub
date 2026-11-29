import type { PlayerExport } from './player-import';
import { scoreRole, type RoleProfile } from './player-analysis';
import type { SquadSolution } from './squad-optimizer';

const TAKERS = {
  corner: { id: 'corner-taker', title: 'Corner taker', slot: 'SP', demands: { corners: 5, technique: 2, crossing: 2 } },
  freeKick: { id: 'free-kick-taker', title: 'Free-kick taker', slot: 'SP', demands: { freeKickTaking: 5, technique: 2, composure: 2 } },
  throwIn: { id: 'throw-in-taker', title: 'Throw-in taker', slot: 'SP', demands: { longThrows: 5, technique: 2, decisions: 2 } }
} as const satisfies Record<string, RoleProfile>;
const AERIAL: RoleProfile = { id: 'aerial-target', title: 'Aerial target', slot: 'SP', demands: { jumpingReach: 4, heading: 4, strength: 2, offTheBall: 2 } };
const COVER: RoleProfile = { id: 'counter-cover', title: 'Counterattack cover', slot: 'SP', demands: { positioning: 4, anticipation: 3, pace: 2, tackling: 2 } };
const MARKER: RoleProfile = { id: 'aerial-marker', title: 'Aerial marker', slot: 'SP', demands: { jumpingReach: 4, marking: 4, heading: 3, concentration: 2 } };
const SCREEN: RoleProfile = { id: 'defensive-screen', title: 'Defensive screen', slot: 'SP', demands: { positioning: 4, decisions: 3, anticipation: 3, concentration: 2 } };
const OUTLET: RoleProfile = { id: 'counter-outlet', title: 'Counterattack outlet', slot: 'SP', demands: { pace: 4, firstTouch: 3, offTheBall: 2, acceleration: 2 } };
const RECEIVER: RoleProfile = { id: 'short-receiver', title: 'Short receiver', slot: 'SP', demands: { firstTouch: 4, passing: 3, decisions: 3, balance: 2 } };

export const SET_PIECE_ROUTINES = {
  'corner-attack': { label: 'Attacking corner', roles: [TAKERS.corner, AERIAL, COVER] },
  'free-kick-attack': { label: 'Attacking free kick', roles: [TAKERS.freeKick, AERIAL, COVER] },
  'throw-in-attack': { label: 'Attacking throw-in', roles: [TAKERS.throwIn, RECEIVER, COVER] },
  'corner-defend': { label: 'Defending corner', roles: [MARKER, SCREEN, OUTLET] },
  'free-kick-defend': { label: 'Defending free kick', roles: [MARKER, SCREEN, OUTLET] },
  'throw-in-defend': { label: 'Defending throw-in', roles: [MARKER, SCREEN, OUTLET] }
} as const;
export type SetPieceRoutine = keyof typeof SET_PIECE_ROUTINES;

type Candidate = { readonly playerId: string; readonly name: string; readonly score: number;
  readonly evidence: ReturnType<typeof scoreRole>['evidence'] };

export function planSetPieceRoles(roster: readonly PlayerExport[], solution: SquadSolution | null,
  routine: SetPieceRoutine, preferences: Readonly<Record<string, string>> = {}) {
  if (!solution?.complete || solution.lineup.length !== 11 || new Set(solution.lineup.map(slot => slot.playerId)).size !== 11) return null;
  const players = new Map(roster.map(player => [player.id, player]));
  if (solution.lineup.some(slot => !players.has(slot.playerId))) return null;
  const roles = SET_PIECE_ROUTINES[routine].roles.map(role => {
    const candidates: Candidate[] = [];
    for (const slot of solution.lineup) {
      if (slot.slot.position === 'GK') continue;
      const player = players.get(slot.playerId)!;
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
