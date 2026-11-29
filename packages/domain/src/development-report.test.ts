import { describe, expect, it } from 'vitest';
import { createDevelopmentReportCsv } from './development-report';
import { planDevelopmentPriorities, type DevelopmentScenario } from './player-development';
import type { PlayerExport } from './player-import';

const player: PlayerExport = {
  id: 'source-player', name: '=Example', position: 'ST', club: null, nationality: null, age: 22,
  source: 'decoded_save', verification: 'verified', actualCa: 158, potentialAbility: 170, draftCa: true,
  attributes: { finishing: 15, offTheBall: 16, anticipation: 14, acceleration: 15,
    composure: 16, pace: 16, firstTouch: 14 }, positions: { ST: 20 }
};
const scenario: DevelopmentScenario = { target: { position: 'ST', roleId: 'poacher', duty: 'attack' },
  benchmark: 18, overrides: { finishing: 16 }, locked: ['pace'] };

describe('explicit hypothetical development allocation and export', () => {
  it('allocates deterministically within observed role gaps and locks without touching the player', () => {
    const baseline = structuredClone(player);
    const assumptions = structuredClone(scenario);
    const plan = planDevelopmentPriorities(player, 'FM2013', '13.3.3f359652', scenario, 5)!;
    expect(plan.used).toBe(5);
    expect(plan.changes.reduce((sum, change) => sum + change.after - change.before, 0)).toBe(5);
    expect(plan.changes.every(change => change.key !== 'pace' && change.after <= 18 && player.attributes[change.key] != null)).toBe(true);
    expect(planDevelopmentPriorities(player, 'FM2013', '13.3.3f359652', scenario, 5)).toEqual(plan);
    expect(player).toEqual(baseline);
    expect(scenario).toEqual(assumptions);
  });

  it('leaves unused points when no observed gap remains and rejects invalid inputs', () => {
    const plan = planDevelopmentPriorities(player, 'FM2013', '13.3.3f359652', { ...scenario, benchmark: 20 }, 40)!;
    expect(plan.used + plan.unused).toBe(40);
    expect(plan.unused).toBeGreaterThan(0);
    expect(planDevelopmentPriorities(player, 'FM2014', null, scenario, 5)).toBeNull();
    expect(planDevelopmentPriorities(player, 'FM2013', null, scenario, 41)).toBeNull();
    expect(planDevelopmentPriorities(player, 'FM2013', null, { ...scenario, overrides: { pace: 20 } }, 5)).toBeNull();
  });

  it('exports both scenarios with source, exact hypotheses, formula-safe names and visibility isolation', () => {
    const scenarios = { A: scenario, B: { ...scenario, overrides: { finishing: 18 } } };
    const realism = createDevelopmentReportCsv(player, 'source-id', 'FM2013', '13.3.3f359652', scenarios, 'realism');
    expect(realism).toContain("\"'=Example\"");
    expect(realism).toContain('"source-id"');
    expect(realism).toContain('"A"');
    expect(realism).toContain('"B"');
    expect(realism).not.toContain('"CA value"');
    expect(realism).not.toContain('"PA value"');
    expect(realism).not.toContain('"158"');
    expect(realism).not.toContain('"170"');
    const editor = createDevelopmentReportCsv(player, 'source-id', 'FM2013', '13.3.3f359652', scenarios, 'editor');
    expect(editor).toContain('"158","Draft","170","Source"');
    expect(editor).toContain('Hypothetical attributes');
    expect(() => createDevelopmentReportCsv(player, 'source-id', 'FM2013', null,
      { A: scenario, B: { ...scenario, overrides: { pace: 20 } } }, 'editor')).toThrow();
  });
});
