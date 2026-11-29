import { beforeAll, describe, expect, it } from 'vitest';
import { buildClubContractRunway, buildYouthPipeline, compareTransferLineup, evaluateTransferAssumptions } from './club-planning';
import { decodeFm2013Save, projectSavePlayer, type DecodedSaveDatabase } from './fm2013-offline';
import { buildSyntheticFm2013Save } from './fm2013-offline/synthetic';

let db: DecodedSaveDatabase;
beforeAll(async () => { db = await decodeFm2013Save(await buildSyntheticFm2013Save(), { fileName: 'planning.fm' }); });

describe('source-bound club contract and financial scenarios', () => {
  it('reports known wages and expiry runway without treating incomplete fields as free', () => {
    const club = db.clubs[0]!;
    const player = db.players.find(item => item.clubUid === club.uid)!;
    const rows = [{ ...player, contract: null }, ...db.players.filter(item => item.uid !== player.uid)];
    const report = buildClubContractRunway(rows, club.uid, db.source.gameDate);
    expect(report.missingWage).toBe(1);
    expect(report.missingExpiry).toBe(1);
    expect(report.totalPlayerWage).toBeNull();
    expect(report.rows.every(row => rows.find(item => item.uid === row.uid)?.clubUid === club.uid)).toBe(true);
    expect(buildClubContractRunway(rows, club.uid, 'invalid').rows.every(row => row.daysRemaining === null)).toBe(true);
  });

  it('calculates explicit fee, wage margin and incremental horizon cost for a purchase', () => {
    const club = db.clubs[0]!;
    const player = db.players.find(item => item.clubUid !== club.uid && !item.isLoanedIn)!;
    const result = evaluateTransferAssumptions(club, player, { decision: 'buy', feeGbp: 1_000_000, weeklyClubWageGbp: 20_000, weeks: 52 })!;
    expect(result.incrementalCash).toBe(-2_040_000);
    expect(result.remainingTransferBudget).toBe(club.transferBudgetGbp! - 1_000_000);
    expect(result.projectedWageBill).toBe(club.weeklyWageBillGbp! + 20_000);
    expect(evaluateTransferAssumptions(club, player, { decision: 'buy', feeGbp: null, weeklyClubWageGbp: null, weeks: 52 })?.status).toBe('insufficient');
    expect(evaluateTransferAssumptions(club, player, { decision: 'buy', feeGbp: 1_500_000_000, weeklyClubWageGbp: 20_000, weeks: 52 })?.status).toBe('exceeds');
  });

  it('models sale or loan wage relief without inventing budget allocation or contract data', () => {
    const club = db.clubs[0]!;
    const player = db.players.find(item => item.clubUid === club.uid && !item.isLoanedIn)!;
    const sale = evaluateTransferAssumptions(club, player, { decision: 'sell', feeGbp: 500_000, weeklyClubWageGbp: null, weeks: 26 })!;
    expect(sale.wageAfter).toBe(0);
    expect(sale.remainingTransferBudget).toBeNull();
    expect(sale.incrementalCash).toBe(500_000 + player.contract!.weeklyWageGbp! * 26);
    expect(evaluateTransferAssumptions(club, { ...player, contract: null }, { decision: 'sell', feeGbp: 0, weeklyClubWageGbp: null, weeks: 26 })?.wageDelta).toBeNull();
    expect(evaluateTransferAssumptions(club, { ...player, isLoanedIn: true }, { decision: 'sell', feeGbp: 0, weeklyClubWageGbp: null, weeks: 26 })).toBeNull();
  });

  it('filters youth by observed age, reports missing ages and omits fit for unsupported roles', () => {
    const club = db.clubs[0]!;
    const roster = db.players.filter(item => item.clubUid === club.uid).map(item => projectSavePlayer(item, db.source, 'realism'));
    const youth = { ...roster[0]!, age: 18, position: null, attributes: {} };
    const unknown = { ...roster[1]!, age: null };
    const report = buildYouthPipeline([youth, unknown, ...roster.slice(2)], '4-3-3', 21)!;
    expect(report.unknownAge).toBe(1);
    expect(report.rows.find(row => row.id === youth.id)?.best).toBeNull();
    expect(report.rows.find(row => row.id === unknown.id)).toBeUndefined();
    expect(buildYouthPipeline(roster, '4-3-3', 30)).toBeNull();
  });

  it('re-solves a visible-attribute XI for roster changes and does not mutate source data', () => {
    const club = db.clubs[0]!;
    const roster = db.players.filter(item => item.clubUid === club.uid).map(item => projectSavePlayer(item, db.source, 'realism'));
    const before = structuredClone(roster);
    const candidate = projectSavePlayer(db.players.find(item => item.clubUid !== club.uid)!, db.source, 'realism');
    const bought = compareTransferLineup(roster, candidate, '4-3-3', 'buy')!;
    expect(bought.rosterAfter).toBe(roster.length + 1);
    expect(bought.after.lineup.length).toBe(new Set(bought.after.lineup.map(item => item.playerId)).size);
    expect(compareTransferLineup(roster, roster[0]!, '4-3-3', 'sell')!.rosterAfter).toBe(roster.length - 1);
    expect(compareTransferLineup(roster, roster[0]!, '4-3-3', 'buy')).toBeNull();
    expect(roster).toEqual(before);
  });
});
