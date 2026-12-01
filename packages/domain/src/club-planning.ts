import type { DecodedSaveClub, DecodedSavePlayer } from './fm2013-offline/types';
import { FORMATIONS, declaredPositions, optimizeSquad, type FormationId } from './squad-optimizer';
import type { PlayerExport } from './player-import';
import { ROLE_PROFILES, scoreRole } from './player-analysis';
import { calendarDateStamp } from './fm2013-calendar-age';
import { compareSquadScenarios } from './squad-scenarios';

const DAY_MS = 86_400_000;
const amount = (value: number | null | undefined): number | null =>
  typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : null;
const signedAmount = (value: number | null | undefined): number | null =>
  typeof value === 'number' && Number.isSafeInteger(value) ? value : null;

export function buildClubContractRunway(players: readonly DecodedSavePlayer[], clubUid: number, gameDate: string | null) {
  const now = calendarDateStamp(gameDate);
  const rows = players.filter(player => player.clubUid === clubUid).map(player => {
    const expiry = calendarDateStamp(player.contract?.expiresAt ?? null);
    return {
      uid: player.uid, name: player.displayName, age: player.calendarAge, position: player.positionSummary,
      wage: amount(player.contract?.weeklyWageGbp), expiry: player.contract?.expiresAt ?? null,
      daysRemaining: now === null || expiry === null ? null : (expiry - now) / DAY_MS,
      loanedIn: player.isLoanedIn
    };
  }).sort((a, b) => (a.daysRemaining ?? Number.MAX_SAFE_INTEGER) - (b.daysRemaining ?? Number.MAX_SAFE_INTEGER) || a.uid - b.uid);
  const knownWage = rows.reduce((total, row) => total + (row.wage ?? 0), 0);
  const missingWage = rows.filter(row => row.wage === null).length;
  const missingExpiry = rows.filter(row => row.daysRemaining === null).length;
  return {
    rows, knownWage, missingWage, missingExpiry,
    totalPlayerWage: missingWage === 0 && rows.length > 0 ? knownWage : null,
    expiringWithinYear: rows.filter(row => row.daysRemaining !== null && row.daysRemaining >= 0 && row.daysRemaining <= 365).length,
    expired: rows.filter(row => row.daysRemaining !== null && row.daysRemaining < 0).length
  };
}

export type TransferDecision = 'buy' | 'sell' | 'renew' | 'loan' | 'keep';
export interface TransferAssumptions {
  readonly decision: TransferDecision;
  readonly feeGbp: number | null;
  readonly weeklyClubWageGbp: number | null;
  readonly weeks: number;
}

export const PLANNING_HORIZONS = [13, 26, 52, 104, 156] as const;

/** Model one explicit transaction vs keeping the current roster. It does not model revenue,
 * registration, loan agreements, sale proceeds retained by the board, inflation or contract expiry. */
export function evaluateTransferAssumptions(
  club: DecodedSaveClub, player: DecodedSavePlayer, assumptions: TransferAssumptions
) {
  const { decision, weeks } = assumptions;
  const belongs = player.clubUid === club.uid;
  if (!PLANNING_HORIZONS.some(value => value === weeks) ||
    (decision === 'buy' ? belongs || player.isLoanedIn : !belongs || (decision !== 'keep' && player.isLoanedIn))) return null;
  if (decision !== 'buy' && decision !== 'sell' && decision !== 'renew' && decision !== 'loan' && decision !== 'keep') return null;
  const fee = decision === 'keep' ? 0 : amount(assumptions.feeGbp);
  const wageBefore = decision === 'buy' ? 0 : amount(player.contract?.weeklyWageGbp);
  const wageAfter = decision === 'keep' ? wageBefore : decision === 'sell' ? 0 : amount(assumptions.weeklyClubWageGbp);
  if ((fee !== null && fee > 1_500_000_000) || (wageAfter !== null && wageAfter > 10_000_000)) return null;
  const cashMovement = fee === null ? null : decision === 'buy' || decision === 'renew' ? -fee : fee;
  const wageDelta = decision === 'keep' ? 0 : wageBefore === null || wageAfter === null ? null : wageAfter - wageBefore;
  const balance = club.financeType === 'none' ? null : signedAmount(club.balanceGbp);
  const transferBudget = club.financeType === 'full' ? amount(club.transferBudgetGbp) : null;
  const wageBill = club.financeType === 'full' ? amount(club.weeklyWageBillGbp) : null;
  const wageBudget = club.financeType === 'full' ? amount(club.weeklyWageBudgetGbp) : null;
  const projectedWageBill = wageBill === null || wageDelta === null || wageBill + wageDelta < 0 ? null : wageBill + wageDelta;
  const remainingWageBudget = projectedWageBill === null || wageBudget === null ? null : wageBudget - projectedWageBill;
  const remainingTransferBudget = decision === 'buy'
    ? transferBudget === null || fee === null ? null : transferBudget - fee
    : decision === 'keep' ? transferBudget : null;
  const immediateCash = balance === null || cashMovement === null ? null : balance + cashMovement;
  const incrementalCash = cashMovement === null || wageDelta === null ? null : cashMovement - wageDelta * weeks;
  const margins = [immediateCash, remainingWageBudget, ...(decision === 'buy' ? [remainingTransferBudget] : [])];
  const status = margins.some(value => value !== null && value < 0) ? 'exceeds' as const
    : margins.some(value => value === null) ? 'insufficient' as const : 'within' as const;
  return {
    decision, weeks, fee, cashMovement, wageBefore, wageAfter, wageDelta, projectedWageBill,
    remainingWageBudget, remainingTransferBudget, immediateCash, incrementalCash, status
  };
}

/** Use visible attributes only, re-solving an unconstrained XI rather than assigning an incoming
 * player automatically to a slot. This is the current formation, not native lineup or match performance. */
export function compareTransferLineup(
  roster: readonly PlayerExport[], candidate: PlayerExport, formation: FormationId, decision: TransferDecision
) {
  const present = roster.some(player => player.id === candidate.id);
  if ((decision === 'buy' && present) || (decision !== 'buy' && !present)) return null;
  const before = optimizeSquad(roster, formation);
  const next = decision === 'buy' ? [...roster, candidate]
    : decision === 'sell' || decision === 'loan' ? roster.filter(player => player.id !== candidate.id) : roster;
  const after = next === roster ? before : optimizeSquad(next, formation);
  return {
    before, after, rosterBefore: roster.length, rosterAfter: next.length,
    fitDelta: compareSquadScenarios(before, after).roleFitDelta
  };
}

/** Deterministic across Rust/JS (UTF-16 lowercase lexical, numeric native UID tie). */
export function compareYouthOrder(a: { age: number; name: string; uid: number | null; id: string },
  b: { age: number; name: string; uid: number | null; id: string }): number {
  const left = a.name.toLowerCase(), right = b.name.toLowerCase();
  return a.age - b.age || (left < right ? -1 : left > right ? 1 : 0) ||
    (a.uid ?? 0) - (b.uid ?? 0) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
}

/** Observed-age pipeline for the selected formation; not a growth or minutes prediction. */
export function buildYouthPipeline(roster: readonly PlayerExport[], formation: FormationId, maxAge: number) {
  if (!Number.isInteger(maxAge) || maxAge < 16 || maxAge > 23) return null;
  const lineup = optimizeSquad(roster, formation);
  const slots = FORMATIONS[formation];
  const rows = roster.filter(player => player.age !== null && Number.isInteger(player.age) && player.age >= 0 && player.age <= maxAge).map(player => {
    const positions = declaredPositions(player.position);
    const candidates = slots.flatMap(slot => {
      const role = ROLE_PROFILES.find(item => item.id === slot.roleId);
      if (!positions.has(slot.position) || !role) return [];
      const result = scoreRole(player, role);
      return result.score === null ? [] : [{ slot, roleTitle: role.title, score: result.score, coverage: result.coverage }];
    }).sort((a, b) => b.score - a.score || b.coverage - a.coverage || a.slot.id.localeCompare(b.slot.id, 'en'));
    const best = candidates[0] ?? null;
    const incumbent = best ? lineup.lineup.find(item => item.slot.id === best.slot.id) ?? null : null;
    return { id: player.id, uid: player.nativeId ?? null, name: player.name, age: player.age!,
      position: player.position, best, incumbent: incumbent?.name ?? null,
      fitGap: best && incumbent ? best.score - incumbent.roleScore : null,
      startsInModel: lineup.lineup.some(item => item.playerId === player.id),
      contractExpiry: player.contractExpiresAt ?? null, wage: player.weeklyWageGbp ?? null };
  }).sort(compareYouthOrder);
  return { rows, unknownAge: roster.filter(player => player.age === null || !Number.isInteger(player.age) || player.age < 0).length };
}
