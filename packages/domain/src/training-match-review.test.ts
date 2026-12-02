import { describe, expect, it } from 'vitest';
import { ATTRIBUTE_LABELS, type PlayerDataset, type PlayerExport } from './player-import';
import { FORMATIONS, optimizeSquad } from './squad-optimizer';
import { createDefaultSquadPlans } from './squad-scenarios';
import { buildTrainingFocus } from './training-focus';
import { buildMatchReview, createMatchReviewCsv, matchReviewFilename, summarizeManualMatchReviews, type MatchReviewInput } from './match-review';

const plan = createDefaultSquadPlans().A;
const attributes = Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key => [key, 15]));
const roster: PlayerExport[] = FORMATIONS[plan.formation].map(slot => ({
  id: slot.id, name: slot.id, age: 24, position: slot.position, nationality: null, club: 'Test',
  attributes: slot.id === 'gk' ? { ...attributes, handling: 8, reflexes: undefined } : attributes,
  source: 'game_export', verification: 'provisional'
}));
const solution = optimizeSquad(roster, plan.formation, plan);
const dataset: PlayerDataset = { source: 'game_export', fileName: 'Club.csv', importedAt: '2013-02-28', players: roster, warnings: [],
  attributeColumns: [], actualCaAvailable: false, potentialAbilityAvailable: false };
const input: MatchReviewInput = { opponent: ' Harbor City ', matchDate: '2013-03-01', goalsFor: 2, goalsAgainst: 1,
  shotsFor: null, shotsAgainst: null, possession: null, intention: '', observation: '=SUM(1,2)', nextAdjustment: 'Improve spacing' };

describe('observed training focus', () => {
  it('ranks weighted gaps and preserves missing observations', () => {
    expect(solution.complete).toBe(true);
    const result = buildTrainingFocus(roster, solution, 15)!;
    expect(result.rows).toHaveLength(11);
    const keeper = result.rows.find(row => row.assignment.playerId === 'gk')!;
    expect(keeper.priorities).toEqual([expect.objectContaining({ key: 'handling', value: 8, priority: expect.any(Number) })]);
    expect(keeper.priorities[0]?.priority).toBeGreaterThan(0);
    expect(keeper.missing).toBe(1);
    expect(result.team.find(row => row.key === 'reflexes')).toMatchObject({ observed: 0, missing: 1, priority: 0 });
    expect(result.team[0]?.key).toBe('handling');
  });
  it('calculates gaps against the explicit reference rather than predicting improvement', () => {
    expect(buildTrainingFocus(roster, solution, 8)?.rows.every(row => !row.priorities.length)).toBe(true);
    expect(buildTrainingFocus(roster, solution, 15)).toEqual(buildTrainingFocus(roster, solution, 15));
    expect(buildTrainingFocus(roster, solution, 21)).toBeNull();
    expect(buildTrainingFocus(roster, solution, 1.5)).toBeNull();
    expect(buildTrainingFocus(roster.slice(1), solution, 15)).toBeNull();
    expect(buildTrainingFocus(roster, null, 15)).toBeNull();
  });
});

describe('manual match review', () => {
  it('keeps intentions separate from observations and preserves unknown metrics', () => {
    const report = buildMatchReview(dataset, plan, 'A', solution, input)!;
    expect(report.observations.opponent).toBe('Harbor City');
    expect(report.observations.shotsFor).toBeNull();
    expect(report.intendedLineup).toHaveLength(11);
    expect(report.source).toBe('game_export');
    const csv = createMatchReviewCsv(report);
    expect(csv).toContain('Manager-authored lineup; not actual match selection');
    expect(csv).toContain('Manual user observation; not verified match data');
    expect(csv).toContain("'=SUM(1,2)");
    expect(csv).not.toMatch(/Actual CA|Actual PA/);
    expect(matchReviewFilename(dataset.fileName)).toBe('ManagerHub-Club-match-review.csv');
    expect(input.opponent).toBe(' Harbor City ');
  });
  it.each([
    { goalsAgainst: null }, { goalsAgainst: -1 }, { goalsFor: 1.5 }, { shotsFor: 1000 },
    { possession: 101 }, { matchDate: '2013-02-29' }, { opponent: ' ' }, { observation: 'x'.repeat(2001) },
    { goalsFor: null, goalsAgainst: null, observation: '' }
  ])('rejects invalid observations %j', change => {
    expect(buildMatchReview(dataset, plan, 'A', solution, { ...input, ...change })).toBeNull();
  });
  it('supports notes-only reviews but rejects inconsistent source or lineup context', () => {
    const notesOnly = { ...input, goalsFor: null, goalsAgainst: null };
    expect(buildMatchReview(dataset, plan, 'A', solution, notesOnly)?.observations.goalsFor).toBeNull();
    expect(buildMatchReview({ ...dataset, source: 'decoded_save' }, plan, 'A', solution, input)).toBeNull();
    expect(buildMatchReview(dataset, plan, 'A', null, input)).toBeNull();
    expect(buildMatchReview(dataset, { ...plan, excludedPlayerIds: ['gk'] }, 'A', solution, input)).toBeNull();
  });
});

describe('manual review summary', () => {
  it('counts only distinct scored observations and excludes ambiguous duplicate fixtures', () => {
    const result = summarizeManualMatchReviews([
      input, { ...input, opponent: 'HARBOR   CITY', goalsFor: 3 },
      { ...input, matchDate: '2013-03-08', goalsFor: 0, goalsAgainst: 0 },
      { ...input, matchDate: '2013-03-10', goalsFor: 0, goalsAgainst: 2 },
      { ...input, matchDate: '2013-03-11', goalsFor: null, goalsAgainst: null },
      { ...input, matchDate: '2013-03-12' }
    ]);
    expect(result).toMatchObject({ snapshots: 6, distinctGroups: 5, ambiguous: 1, missingScore: 1,
      scored: 3, wins: 1, draws: 1, losses: 1, goalsFor: 2, goalsAgainst: 3, invalid: 0 });
  });
  it('keeps goal totals unknown without a unique scored observation', () => {
    expect(summarizeManualMatchReviews([input, input, { ...input, matchDate: 'bad' }])).toMatchObject({
      ambiguous: 1, invalid: 1, scored: 0, goalsFor: null, goalsAgainst: null
    });
  });
});
