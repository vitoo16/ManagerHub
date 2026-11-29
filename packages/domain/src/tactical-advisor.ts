import { hasCompleteSquadLineup, type SquadSolution } from './squad-optimizer';
import { diagnoseTacticalScenario, applyTacticalDiagnosticAdjustment, type TacticalAdjustmentId } from './tactical-diagnostics';
import { analyzeRoleInteractions, applyRoleInteractionAdjustment, isRoleAdjustmentId, type RoleInteractionFinding } from './role-interactions';
import type { TacticalScenario } from './tactical-scenarios';

type Warning = { readonly key: string; readonly title: string; readonly players: readonly string[] };
type Adjustment = { readonly kind: 'shape'; readonly id: TacticalAdjustmentId }
  | { readonly kind: 'role'; readonly finding: RoleInteractionFinding };
const shapeKey = (id: string) => 'shape:' + id;
const roleKey = (finding: RoleInteractionFinding) => 'role:' + finding.id + ':' + finding.slotIds.join(',');

function inspect(scenario: TacticalScenario, solution: SquadSolution) {
  const candidates: { warning: Warning; adjustment: Adjustment; explanation: string }[] = [];
  for (const item of diagnoseTacticalScenario(scenario, solution).diagnostics) {
    if (item.id === 'incomplete-xi') continue;
    candidates.push({ warning: { key: shapeKey(item.id), title: item.title, players: [] }, adjustment: { kind: 'shape', id: item.id }, explanation: item.adjustment });
  }
  for (const finding of analyzeRoleInteractions(scenario, solution).findings) {
    if (!isRoleAdjustmentId(finding.id)) continue;
    candidates.push({ warning: { key: roleKey(finding), title: finding.title, players: finding.playerNames }, adjustment: { kind: 'role', finding }, explanation: finding.suggestion });
  }
  return candidates;
}

export function reviewTacticalCautions(scenario: TacticalScenario, solution: SquadSolution | null): readonly Warning[] | null {
  return hasCompleteSquadLineup(solution, scenario.formation) ? inspect(scenario, solution).map(item => item.warning) : null;
}

/** Re-evaluate each existing guided adjustment independently against both rule sets.
 * No new model, expected goals, probabilities, or automated scenario application. */
export function previewTacticalAlternatives(scenario: TacticalScenario, solution: SquadSolution | null) {
  if (!hasCompleteSquadLineup(solution, scenario.formation)) return null;
  const baseline = inspect(scenario, solution);
  const baselineKeys = new Set(baseline.map(item => item.warning.key));
  const alternatives = baseline.map(item => {
    const adjusted = item.adjustment.kind === 'shape' ? applyTacticalDiagnosticAdjustment(scenario, item.adjustment.id)
      : applyRoleInteractionAdjustment(scenario, solution, item.adjustment.finding);
    const after = inspect(adjusted, solution);
    const afterKeys = new Set(after.map(entry => entry.warning.key));
    return {
      ...item, cautionCount: after.length,
      resolved: baseline.filter(entry => !afterKeys.has(entry.warning.key)).map(entry => entry.warning),
      introduced: after.filter(entry => !baselineKeys.has(entry.warning.key)).map(entry => entry.warning),
      targetResolved: !afterKeys.has(item.warning.key)
    };
  }).sort((a, b) => a.introduced.length - b.introduced.length || b.resolved.length - a.resolved.length || a.warning.key.localeCompare(b.warning.key, 'en'));
  return { cautions: baseline.map(item => item.warning), alternatives };
}
