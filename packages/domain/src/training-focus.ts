import { isBoundedInteger } from './local-record-validation';
import { ROLE_PROFILES, roleDevelopmentPriority, scoreRole } from './player-analysis';
import type { AttributeKey, PlayerExport } from './player-import';
import { resolveSquadLineup, type SquadSolution } from './squad-optimizer';

export function isTrainingBenchmark(value: unknown): value is number { return isBoundedInteger(value, 1, 20); }

/** Priorities reflect the visible current XI and manager-selected reference only. */
export function buildTrainingFocus(roster: readonly PlayerExport[], solution: SquadSolution | null, benchmark: number) {
  if (!isTrainingBenchmark(benchmark)) return null;
  const lineup = resolveSquadLineup(roster, solution);
  if (!lineup) return null;
  const roles = new Map(ROLE_PROFILES.map(role => [role.id, role]));
  const team = new Map<AttributeKey, { key: AttributeKey; priority: number; affected: number; observed: number; missing: number }>();
  const metric = (key: AttributeKey) => {
    const existing = team.get(key);
    if (existing) return existing;
    const next = { key, priority: 0, affected: 0, observed: 0, missing: 0 };
    team.set(key, next);
    return next;
  };
  const rows = lineup.map(({ assignment, player }) => {
    const role = roles.get(assignment.slot.roleId)!;
    const fit = scoreRole(player, role);
    const priorities = fit.evidence.map(({ attribute, value, weight }) => {
      const priority = roleDevelopmentPriority(value, benchmark, weight);
      const group = metric(attribute);
      group.priority += priority;
      group.observed++;
      if (priority > 0) group.affected++;
      return { key: attribute, value, priority };
    }).filter(row => row.priority > 0).sort((a, b) => b.priority - a.priority || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
    for (const key of fit.missing) metric(key).missing++;
    return { assignment, nativeId: player.nativeId ?? null, roleTitle: role.title, missing: fit.missing.length, priorities };
  });
  return { benchmark, rows, team: [...team.values()].sort((a, b) => b.priority - a.priority || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0)) };
}
