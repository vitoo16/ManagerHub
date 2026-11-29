import { describe, expect, it } from 'vitest';
import { ATTRIBUTE_LABELS, type PlayerExport } from './player-import';
import { FORMATIONS, optimizeSquad } from './squad-optimizer';
import { buildClubContinuity, type ContinuityCriteria } from './club-continuity';
import { calendarAnniversary, calendarDateStamp } from './fm2013-calendar-age';
import type { SquadPlanConfig } from './squad-scenarios';

const attributes = Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key => [key, 15]));
const player = (id: string, position: string): PlayerExport => ({
  id, name: id, position, age: 23, club: 'Test', nationality: null, attributes,
  birthDate: '1990-02-28', weeklyWageGbp: 1000, contractExpiresAt: '2020-01-01',
  source: 'decoded_save', verification: 'verified'
});
const config: SquadPlanConfig = { formation: '4-3-3', lockedSlots: { gk: 'gk' }, excludedPlayerIds: ['excluded'] };
const criteria: ContinuityCriteria = { years: 3, maxAge: 34, maximumWeeklyWageGbp: null, minimumAverageFit: 60 };
const list = [...FORMATIONS['4-3-3'].map(slot => player(slot.id, slot.position)), player('reserve', 'GK'), player('excluded', 'GK')];
const gameDate = '2013-02-28';
const report = (roster: readonly PlayerExport[], settings = criteria) => buildClubContinuity(roster, config, optimizeSquad(roster, config.formation, config), gameDate, settings)!;

describe('contract-based club continuity', () => {
  it('uses the shared strict calendar policy and exact anniversaries', () => {
    expect(calendarDateStamp('2013-02-29')).toBeNull();
    expect(calendarAnniversary('2012-02-29', 1)).toBe('2013-03-01');
    expect(calendarAnniversary('2012-02-29', 4)).toBe('2016-02-29');
    expect(calendarAnniversary('2013-13-01', 3)).toBeNull();
  });
  it('replaces an expiring pinned starter with an internal candidate and preserves current plan', () => {
    const roster = list.map(p => p.id === 'gk' ? { ...p, contractExpiresAt: '2016-02-28' } : p);
    const result = report(roster);
    expect(result.horizon).toBe('2016-02-28');
    expect(result.atRisk).toBe(1);
    expect(result.releasedPins).toEqual(['gk']);
    expect(result.rows.find(row => row.assignment.playerId === 'gk')?.issues).toContain('contract-ending');
    expect(result.future.lineup.find(row => row.slot.id === 'gk')?.playerId).toBe('reserve');
    expect(new Set(result.future.lineup.map(row => row.playerId)).size).toBe(11);
    expect(config.lockedSlots.gk).toBe('gk');
  });
  it('does not assume unknown contract, age or loan retention', () => {
    const roster = list.map(p => p.id === 'gk' ? { ...p, contractExpiresAt: null }
      : p.id === 'reserve' ? { ...p, birthDate: null, isLoanedIn: true } : p);
    const result = report(roster);
    expect(result.future.complete).toBe(false);
    expect(result.fitGoalMet).toBeNull();
    expect(result.futureWages.total).toBeNull();
    expect(result.rows.find(row => row.assignment.playerId === 'gk')?.issues).toContain('contract-unknown');
  });
  it('applies hard wage and age ceilings before solving and an independent role-fit goal after solving', () => {
    const roster = list.map(p => p.id === 'gk' ? { ...p, birthDate: '1979-01-01', weeklyWageGbp: 3000 } : p);
    const result = report(roster, { ...criteria, maximumWeeklyWageGbp: 1500, minimumAverageFit: 100 });
    expect(result.rows.find(row => row.assignment.playerId === 'gk')?.issues).toEqual(['age-limit', 'wage-limit']);
    expect(result.future.complete).toBe(true);
    expect(result.fitGoalMet).toBe(false);
    expect(result.futureWages.total).toBe(11_000);
    expect(result.currentWages.total).toBe(13_000);
  });
  it('keeps unknown wages unknown without treating them as free, and excludes them if there is a wage ceiling', () => {
    const roster = list.map(p => p.id === 'gk' ? { ...p, weeklyWageGbp: null } : p);
    const unconstrained = report(roster);
    expect(unconstrained.futureWages).toEqual({ known: 10_000, missing: 1, total: null });
    const capped = report(roster, { ...criteria, maximumWeeklyWageGbp: 1000 });
    expect(capped.futureWages.total).toBe(11_000);
    expect(capped.rows.find(row => row.assignment.playerId === 'gk')?.issues).toContain('wage-unknown');
  });
  it('rejects inconsistent source identity, dates, plans and invalid criteria', () => {
    const solution = optimizeSquad(list, config.formation, config);
    expect(buildClubContinuity(list, config, solution, '2013-02-30', criteria)).toBeNull();
    expect(buildClubContinuity(list, config, solution, gameDate, { ...criteria, maxAge: 100 })).toBeNull();
    expect(buildClubContinuity([...list, list.at(-1)!], config, solution, gameDate, criteria)).toBeNull();
    expect(buildClubContinuity(list, { ...config, lockedSlots: { rb: 'gk' } }, solution, gameDate, criteria)).toBeNull();
  });
});
