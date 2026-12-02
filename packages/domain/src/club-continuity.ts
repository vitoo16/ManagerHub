import { hasExactKeys, isBoundedInteger } from './local-record-validation';
import type { PlayerExport } from './player-import';
import { calculateCalendarAge, calendarAnniversary, calendarDateStamp } from './fm2013-calendar-age';
import { optimizeSquad, type SquadSolution } from './squad-optimizer';
import { compareSquadScenarios, resolvePlanLineup, type SquadPlanConfig } from './squad-scenarios';

export const CONTINUITY_YEARS = [1, 3, 5] as const;
export type ContinuityYears = typeof CONTINUITY_YEARS[number];
export interface ContinuityCriteria {
  readonly years: ContinuityYears;
  readonly maxAge: number;
  readonly maximumWeeklyWageGbp: number | null;
  readonly minimumAverageFit: number;
}
export function isContinuityCriteria(value: unknown): value is ContinuityCriteria {
  return hasExactKeys(value, ['years', 'maxAge', 'maximumWeeklyWageGbp', 'minimumAverageFit']) &&
    CONTINUITY_YEARS.some(year => year === value.years) && isBoundedInteger(value.maxAge, 18, 45) &&
    isBoundedInteger(value.minimumAverageFit, 0, 100) &&
    (value.maximumWeeklyWageGbp === null || isBoundedInteger(value.maximumWeeklyWageGbp, 0, 10_000_000));
}
type RetentionIssue = 'contract-ending' | 'contract-unknown' | 'loaned-in' | 'age-limit' | 'age-unknown' | 'wage-limit' | 'wage-unknown' | 'excluded';

/** Snapshot sensitivity with unchanged visible attributes. No assumption of growth, renewal,
 * fitness, future trade fees, or actual club policy. Filter explicit hard constraints before solving. */
export function buildClubContinuity(roster: readonly PlayerExport[], plan: SquadPlanConfig,
  baseline: SquadSolution | null, gameDate: string | null, criteria: ContinuityCriteria) {
  const current = resolvePlanLineup(roster, plan, baseline);
  if (!baseline || !current || !gameDate || !isContinuityCriteria(criteria)) return null;
  const horizon = calendarAnniversary(gameDate, criteria.years);
  if (horizon === null) return null;
  const excluded = new Set(plan.excludedPlayerIds);
  const players = new Map(roster.map(player => {
    const issues: RetentionIssue[] = [];
    const expiry = player.contractExpiresAt ?? null;
    if (player.isLoanedIn) issues.push('loaned-in');
    if (calendarDateStamp(expiry) === null) issues.push('contract-unknown');
    else if (expiry! <= horizon) issues.push('contract-ending');
    const calculated = player.birthDate ? calculateCalendarAge(player.birthDate, horizon) : null;
    const ageAtHorizon = calculated?.status === 'calculated' ? calculated.value : null;
    if (ageAtHorizon === null) issues.push('age-unknown');
    else if (ageAtHorizon > criteria.maxAge) issues.push('age-limit');
    const wage = player.weeklyWageGbp;
    const weeklyWage = typeof wage === 'number' && Number.isSafeInteger(wage) && wage >= 0 ? wage : null;
    if (criteria.maximumWeeklyWageGbp !== null) {
      if (weeklyWage === null) issues.push('wage-unknown');
      else if (weeklyWage > criteria.maximumWeeklyWageGbp) issues.push('wage-limit');
    }
    if (excluded.has(player.id)) issues.push('excluded');
    return [player.id, { player, ageAtHorizon, expiry, weeklyWage, issues }] as const;
  }));
  if (players.size !== roster.length) return null;
  const retained = [...players.values()].filter(row => row.issues.length === 0).map(row => row.player);
  const retainedIds = new Set(retained.map(player => player.id));
  // Pins describe the current plan, not a guarantee at the horizon. Keep valid pins and
  // identify those made ineligible by the explicit continuity assumptions.
  const locks = Object.fromEntries(Object.entries(plan.lockedSlots).filter(([, id]) => retainedIds.has(id)));
  const future = optimizeSquad(retained, plan.formation, { lockedSlots: locks });
  const futureBySlot = new Map(future.lineup.map(row => [row.slot.id, row]));
  const rows = current.map(({ assignment, player }) => {
    const replacement = futureBySlot.get(assignment.slot.id) ?? null;
    const observed = players.get(player.id)!;
    return { assignment, ageAtHorizon: observed.ageAtHorizon, expiry: observed.expiry, issues: observed.issues,
      replacement, replacementAge: replacement ? players.get(replacement.playerId)?.ageAtHorizon ?? null : null };
  });
  const wages = (solution: SquadSolution) => {
    if (!solution.complete) return { known: null, missing: null, total: null };
    const entries = solution.lineup.map(row => players.get(row.playerId)?.weeklyWage ?? null);
    const known = entries.reduce<number>((sum, wage) => sum + (wage ?? 0), 0);
    const missing = entries.filter(value => value === null).length;
    return { known, missing, total: missing === 0 ? known : null };
  };
  return { horizon, rows, future, currentWages: wages(baseline), futureWages: wages(future),
    rosterCount: players.size, retainedCount: retained.length,
    atRisk: rows.filter(row => row.issues.length > 0).length,
    releasedPins: Object.keys(plan.lockedSlots).filter(slotId => !retainedIds.has(plan.lockedSlots[slotId]!)),
    fitGoalMet: future.complete && future.averageRoleScore !== null ? future.averageRoleScore >= criteria.minimumAverageFit : null,
    comparison: compareSquadScenarios(baseline, future) };
}
