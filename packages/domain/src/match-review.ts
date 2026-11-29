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

/** User observations, not native event decoding. Retain missing values as null. */
export function buildMatchReview(dataset: PlayerDataset, plan: SquadPlanConfig, active: SquadPlanKey,
  solution: SquadSolution | null, input: MatchReviewInput) {
  if (dataset.source === 'decoded_save' && (!dataset.saveId || dataset.clubFilterUid == null)) return null;
  const lineup = resolvePlanLineup(dataset.players, plan, solution);
  const opponent = input.opponent.trim();
  const observation = input.observation.trim();
  const validNumber = (value: number | null, max: number) => value === null || (Number.isInteger(value) && value >= 0 && value <= max);
  if (!lineup || !opponent || opponent.length > 120 || calendarDateStamp(input.matchDate) === null ||
      !validNumber(input.goalsFor, 99) || !validNumber(input.goalsAgainst, 99) ||
      (input.goalsFor === null) !== (input.goalsAgainst === null) ||
      !validNumber(input.shotsFor, 999) || !validNumber(input.shotsAgainst, 999) || !validNumber(input.possession, 100) ||
      [input.intention, input.observation, input.nextAdjustment].some(value => value.length > 2000) ||
      (input.goalsFor === null && input.shotsFor === null && input.shotsAgainst === null && input.possession === null && !observation)) return null;
  return {
    source: dataset.source, fileName: dataset.fileName, verification: dataset.saveVerification ?? 'provisional',
    edition: dataset.saveEdition ?? null, build: dataset.saveBuild ?? null, saveDate: dataset.saveGameDate ?? null,
    clubName: dataset.clubFilterName ?? null, plan: active, formation: plan.formation,
    intendedLineup: lineup.map(({ assignment, player }) => ({ slot: assignment.slot.label, name: player.name })),
    observations: { ...input, opponent, intention: input.intention.trim(), observation, nextAdjustment: input.nextAdjustment.trim() }
  };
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
