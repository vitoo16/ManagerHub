import { hasExactKeys, isBoundedInteger } from './local-record-validation';
import { calendarDateStamp } from './fm2013-calendar-age';
import type { PlayerDataset } from './player-import';
import { resolvePlanLineup, type SquadPlanConfig, type SquadPlanKey } from './squad-scenarios';
import type { SquadSolution } from './squad-optimizer';
import { encodeCsv, rosterReportFilename } from './csv';

export interface MatchReviewInput {
  readonly opponent: string;
  readonly matchDate: string;
  readonly goalsFor: number | null;
  readonly goalsAgainst: number | null;
  readonly shotsFor: number | null;
  readonly shotsAgainst: number | null;
  readonly possession: number | null;
  readonly intention: string;
  readonly observation: string;
  readonly nextAdjustment: string;
}

const REVIEW_KEYS = ['opponent', 'matchDate', 'goalsFor', 'goalsAgainst', 'shotsFor', 'shotsAgainst', 'possession', 'intention', 'observation', 'nextAdjustment'] as const;

export function normalizeMatchReviewInput(input: unknown): MatchReviewInput | null {
  if (!hasExactKeys(input, REVIEW_KEYS) || typeof input.opponent !== 'string' || typeof input.matchDate !== 'string' ||
      typeof input.intention !== 'string' || typeof input.observation !== 'string' || typeof input.nextAdjustment !== 'string') return null;
  const opponent = input.opponent.trim();
  const observation = input.observation.trim();
  const metric = (value: unknown, max: number): value is number | null => value === null || isBoundedInteger(value, 0, max);
  if (!opponent || opponent.length > 120 || calendarDateStamp(input.matchDate) === null ||
      !metric(input.goalsFor, 99) || !metric(input.goalsAgainst, 99) || (input.goalsFor === null) !== (input.goalsAgainst === null) ||
      !metric(input.shotsFor, 999) || !metric(input.shotsAgainst, 999) || !metric(input.possession, 100) ||
      [input.intention, input.observation, input.nextAdjustment].some(value => value.length > 2000) ||
      (input.goalsFor === null && input.shotsFor === null && input.shotsAgainst === null && input.possession === null && !observation)) return null;
  return { opponent, matchDate: input.matchDate, goalsFor: input.goalsFor, goalsAgainst: input.goalsAgainst,
    shotsFor: input.shotsFor, shotsAgainst: input.shotsAgainst, possession: input.possession,
    intention: input.intention.trim(), observation, nextAdjustment: input.nextAdjustment.trim() };
}

export interface MatchReviewContext {
  readonly source: PlayerDataset['source'];
  readonly fileName: string;
  readonly verification: NonNullable<PlayerDataset['saveVerification']>;
  readonly edition: string | null;
  readonly build: string | null;
  readonly saveDate: string | null;
  readonly clubName: string | null;
  readonly plan: SquadPlanKey;
  readonly formation: SquadPlanConfig['formation'];
  readonly intendedLineup: readonly { readonly slot: string; readonly name: string }[];
}

/** Context is derived from the validated XI, never from manual notes. */
export function buildMatchReviewContext(dataset: PlayerDataset, plan: SquadPlanConfig, active: SquadPlanKey,
  solution: SquadSolution | null): MatchReviewContext | null {
  if (dataset.source === 'decoded_save' && (!dataset.saveId || dataset.clubFilterUid == null)) return null;
  const lineup = resolvePlanLineup(dataset.players, plan, solution);
  if (!lineup) return null;
  return {
    source: dataset.source, fileName: dataset.fileName, verification: dataset.saveVerification ?? 'provisional',
    edition: dataset.saveEdition ?? null, build: dataset.saveBuild ?? null, saveDate: dataset.saveGameDate ?? null,
    clubName: dataset.clubFilterName ?? null, plan: active, formation: plan.formation,
    intendedLineup: lineup.map(({ assignment, player }) => ({ slot: assignment.slot.label, name: player.name }))
  };
}

/** User observations, not native event decoding. Retain missing values as null. */
export function buildMatchReviewFromContext(context: MatchReviewContext | null, input: MatchReviewInput) {
  const observations = normalizeMatchReviewInput(input);
  if (!context || !observations) return null;
  return {
    ...context,
    observations
  };
}

export function buildMatchReview(dataset: PlayerDataset, plan: SquadPlanConfig, active: SquadPlanKey,
  solution: SquadSolution | null, input: MatchReviewInput) {
  return buildMatchReviewFromContext(buildMatchReviewContext(dataset, plan, active, solution), input);
}

type MatchReview = NonNullable<ReturnType<typeof buildMatchReview>>;
export function createMatchReviewCsv(review: MatchReview): string {
  const context = [review.source, review.fileName, review.verification, review.edition, review.build, review.saveDate, review.clubName, review.plan, review.formation, review.observations.opponent, review.observations.matchDate] as const;
  const rows: (string | number | null)[][] = [['Source', 'Filename', 'Verification', 'Edition', 'Build', 'Save date', 'Club', 'Plan', 'Formation', 'Opponent (user)', 'Match date (user)', 'Section', 'Field', 'Value', 'Provenance']];
  for (const row of review.intendedLineup) rows.push([...context, 'Intended XI', row.slot, row.name, 'Manager-authored lineup; not actual match selection']);
  const { goalsFor, goalsAgainst, shotsFor, shotsAgainst, possession, intention, observation, nextAdjustment } = review.observations;
  for (const [field, value] of [['Goals for', goalsFor], ['Goals against', goalsAgainst], ['Shots for', shotsFor], ['Shots against', shotsAgainst], ['Possession (%)', possession], ['Observed notes', observation]] as const)
    rows.push([...context, 'User observation', field, value, 'Manual user observation; not verified match data']);
  for (const [field, value] of [['Intended approach', intention], ['Next adjustment', nextAdjustment]] as const)
    rows.push([...context, 'Manager notes', field, value, 'User-authored planning note']);
  return encodeCsv(rows);
}
export function matchReviewFilename(fileName: string): string { return rosterReportFilename(fileName, 'match-review'); }

/** Aggregate distinct manual observations only. Repeated date/opponent groups are ambiguous,
 * not multiple matches; exclude those groups and any missing scores from results. */
export function summarizeManualMatchReviews(inputs: readonly MatchReviewInput[]) {
  const groups = new Map<string, MatchReviewInput[]>();
  let invalid = 0;
  for (const input of inputs) {
    const review = normalizeMatchReviewInput(input);
    if (!review) { invalid++; continue; }
    const key = JSON.stringify([review.matchDate, review.opponent.normalize('NFKC').toLowerCase().replace(/\s+/gu, ' ')]);
    const group = groups.get(key);
    if (group) group.push(review);
    else groups.set(key, [review]);
  }
  let ambiguous = 0, missingScore = 0, wins = 0, draws = 0, losses = 0, goalsFor = 0, goalsAgainst = 0;
  for (const group of groups.values()) {
    if (group.length !== 1) { ambiguous++; continue; }
    const review = group[0]!;
    if (review.goalsFor === null || review.goalsAgainst === null) { missingScore++; continue; }
    if (review.goalsFor > review.goalsAgainst) wins++;
    else if (review.goalsFor === review.goalsAgainst) draws++;
    else losses++;
    goalsFor += review.goalsFor;
    goalsAgainst += review.goalsAgainst;
  }
  const scored = wins + draws + losses;
  return { snapshots: inputs.length, distinctGroups: groups.size, invalid, ambiguous, missingScore, scored, wins, draws, losses,
    goalsFor: scored ? goalsFor : null, goalsAgainst: scored ? goalsAgainst : null };
}
