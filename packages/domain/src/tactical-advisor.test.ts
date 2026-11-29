import { describe, expect, it } from 'vitest';
import { FORMATIONS, type SquadSolution } from './squad-optimizer';
import { defaultTacticalScenario } from './tactical-state';
import { positionTacticalSlot } from './tactical-scenarios';
import { previewTacticalAlternatives, reviewTacticalCautions } from './tactical-advisor';

const solution: SquadSolution = { formation: '4-3-3', complete: true,
  lineup: FORMATIONS['4-3-3'].map(slot => ({ slot, playerId: slot.id, name: slot.id, roleScore: 80, coverage: 1 })),
  averageRoleScore: 80, diagnostics: [], reason: null, model: 'role-fit-heuristic-v1' };

describe('offline tactical advisor', () => {
  it('previews existing guidance without mutating the scenario', () => {
    const base = defaultTacticalScenario('4-3-3');
    const scenario = { ...base, instructions: { ...base.instructions, defensiveLine: 'high' as const, pressing: 'low' as const } };
    const before = structuredClone(scenario);
    const result = previewTacticalAlternatives(scenario, solution)!;
    const alternative = result.alternatives.find(item => item.warning.key === 'shape:high-line-low-press')!;
    expect(alternative.targetResolved).toBe(true);
    expect(alternative.resolved.map(item => item.key)).toContain('shape:high-line-low-press');
    expect(alternative.cautionCount).toBe(result.cautions.length - alternative.resolved.length + alternative.introduced.length);
    expect(scenario).toEqual(before);
    expect(reviewTacticalCautions(scenario, solution)).toEqual(result.cautions);
  });
  it('evaluates role and shape adjustments against both sets and keeps independent previews', () => {
    let scenario = defaultTacticalScenario('4-3-3');
    scenario = positionTacticalSlot(scenario, 'possession', 'lb', { x: 3, y: 5 });
    scenario = positionTacticalSlot(scenario, 'possession', 'rb', { x: 17, y: 5 });
    scenario = positionTacticalSlot(scenario, 'possession', 'cm', { x: 10, y: 7 });
    const report = previewTacticalAlternatives(scenario, solution)!;
    expect(report.alternatives.some(item => item.adjustment.kind === 'role')).toBe(true);
    expect(report.alternatives.some(item => item.adjustment.kind === 'shape')).toBe(true);
    expect(report.alternatives.every(item => item.cautionCount === report.cautions.length - item.resolved.length + item.introduced.length)).toBe(true);
    expect(report).toEqual(previewTacticalAlternatives(scenario, solution));
  });
  it('does not advise on incomplete or structurally invalid lineups', () => {
    const scenario = defaultTacticalScenario('4-3-3');
    expect(previewTacticalAlternatives(scenario, null)).toBeNull();
    expect(previewTacticalAlternatives(scenario, { ...solution, lineup: solution.lineup.slice(1) })).toBeNull();
    expect(reviewTacticalCautions(scenario, { ...solution, complete: false })).toBeNull();
  });
});
