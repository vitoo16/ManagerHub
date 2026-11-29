import { describe, expect, it } from 'vitest';
import { ATTRIBUTE_LABELS, type PlayerExport } from './player-import';
import { FORMATIONS, optimizeSquad, resolveSquadLineup } from './squad-optimizer';
import { buildLeadershipCandidates, buildMatchdayContingency } from './matchday';
import type { SquadPlanConfig } from './squad-scenarios';

const attributes = Object.fromEntries(Object.keys(ATTRIBUTE_LABELS).map(key => [key, 15]));
const player = (id: string, position: string, values = attributes): PlayerExport => ({
  id, name: id, position, age: 25, club: 'Test club', nationality: null,
  attributes: values, source: 'game_export', verification: 'provisional'
});
const starters = FORMATIONS['4-3-3'].map(slot => player(slot.id, slot.position));
const roster = [...starters, player('reserve-gk', 'GK'), player('reserve-cm', 'CM'), player('reserve-rb', 'RB')];
const plan: SquadPlanConfig = { formation: '4-3-3', lockedSlots: { gk: 'gk', rb: 'rb' }, excludedPlayerIds: ['reserve-rb'] };
const baseline = optimizeSquad(roster, plan.formation, plan);

describe('matchday preparation', () => {
  it('uses one canonical XI identity validator for dependent planning features', () => {
    expect(resolveSquadLineup(roster, baseline)).toHaveLength(11);
    expect(resolveSquadLineup(roster.filter(p => p.id !== 'gk'), baseline)).toBeNull();
    expect(resolveSquadLineup([...roster, roster[0]!], baseline)).toBeNull();
    expect(resolveSquadLineup(roster, { ...baseline, lineup: [baseline.lineup[0]!, ...baseline.lineup.slice(0, 10)] })).toBeNull();
  });
  it('releases only an absent starter pin and maintains all other direct-replacement positions', () => {
    const result = buildMatchdayContingency(roster, plan, baseline, ['gk'], 'preserve-slots')!;
    expect(result.solution.complete).toBe(true);
    expect(result.releasedPins).toEqual(['gk']);
    expect(result.incoming.map(item => item.playerId)).toEqual(['reserve-gk']);
    expect(result.comparison.changedSlots).toBe(1);
    expect(result.solution.lineup.filter(item => item.slot.id !== 'gk')).toEqual(baseline.lineup.filter(item => item.slot.id !== 'gk'));
    expect(plan.lockedSlots.gk).toBe('gk');
    expect(baseline.lineup[0]?.playerId).toBe('gk');
  });
  it('preserves explicit exclusions and reports infeasibility instead of making up replacements', () => {
    const result = buildMatchdayContingency(roster, plan, baseline, ['rb'], 'reorganize')!;
    expect(result.solution.complete).toBe(false);
    expect(result.comparison.roleFitDelta).toBeNull();
  });
  it('rejects non-starting, duplicate, oversized and empty absence lists', () => {
    for (const ids of [[], ['reserve-gk'], ['gk', 'gk'], ['gk', 'rb', 'lcb', 'rcb']])
      expect(buildMatchdayContingency(roster, plan, baseline, ids, 'preserve-slots')).toBeNull();
  });
  it('re-solves versatile candidates rather than duplicating them in a reorganization', () => {
    const alternate = [...starters.filter(p => p.id !== 'rb'), player('utility', 'RB/RW'), player('reserve', 'RW')];
    const config: SquadPlanConfig = { formation: '4-3-3', lockedSlots: {}, excludedPlayerIds: [] };
    const initial = optimizeSquad(alternate, config.formation, config);
    const rw = initial.lineup.find(item => item.slot.id === 'rw')!.playerId;
    const result = buildMatchdayContingency(alternate, config, initial, [rw], 'reorganize')!;
    expect(result.solution.complete).toBe(true);
    expect(result.solution.lineup.some(item => item.playerId === rw)).toBe(false);
    expect(new Set(result.solution.lineup.map(item => item.playerId)).size).toBe(11);
  });
  it('ranks only starters with both observed leadership inputs and keeps missing values visible', () => {
    const list = roster.map(p => p.id === 'gk' ? { ...p, attributes: { ...p.attributes, leadership: 20, teamwork: 19 } }
      : p.id === 'rb' ? { ...p, attributes: { ...p.attributes, leadership: 20, teamwork: undefined } } : p);
    const report = buildLeadershipCandidates(list, baseline)!;
    expect(report.candidates[0]?.id).toBe('gk');
    expect(report.missing).toBe(1);
    expect(report.rows.find(row => row.id === 'rb')?.teamwork).toBeNull();
    expect(report.candidates.some(row => row.id.startsWith('reserve'))).toBe(false);
    expect(buildLeadershipCandidates(list, null)).toBeNull();
  });
});
