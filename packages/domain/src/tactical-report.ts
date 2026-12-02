import { encodeCsv, rosterReportFilename } from './csv';
import { FORMATIONS, type SquadSolution } from './squad-optimizer';
import { diagnoseTacticalScenario, type TacticalDiagnosticReport } from './tactical-diagnostics';
import { tacticalPosition, type TacticalScenario } from './tactical-scenarios';
import type { SquadPlanKey } from './squad-scenarios';

/** A manager-authored scenario export; never a native FM tactic or save writer. */
const columns = [
  'Plan', 'Formation', 'Section', 'Phase', 'Slot', 'Player', 'Value',
  'Evidence', 'Model', 'Limitations'
] as const;
const disclaimer = 'Manager-authored scenario, not native FM2013 tactics, CA/PA or predicted match outcomes.';



export function createTacticalScenarioCsv(
  plan: SquadPlanKey, scenario: TacticalScenario, solution: SquadSolution | null,
  report: TacticalDiagnosticReport = diagnoseTacticalScenario(scenario, solution),
  lineupSource = 'imported player export / heuristic XI'
): string {
  const slots = FORMATIONS[scenario.formation];
  const assigned = new Map(
    solution?.formation === scenario.formation ? solution.lineup.map(entry => [entry.slot.id, entry.name] as const) : []
  );
  const rows: (string | number)[][] = [[...columns]];
  const add = (section: string, phase: string, slot: string, player: string, value: string, evidence: string) =>
    rows.push([plan, scenario.formation, section, phase, slot, player, value, evidence, report.model, disclaimer]);

  add('Lineup', '', '', '', report.lineupEvidence, lineupSource);
  for (const [key, value] of Object.entries(scenario.instructions)) {
    add('Instruction', '', '', '', key + '=' + value, 'manager-authored');
  }
  for (const phase of ['possession', 'defending'] as const) {
    for (const slot of slots) {
      const point = tacticalPosition(scenario, phase, slot.id);
      add('Position', phase, slot.label, assigned.get(slot.id) ?? 'Unassigned',
        'x=' + point.x + ';y=' + point.y, 'manager-authored pitch grid 1..19');
    }
  }
  for (const finding of report.diagnostics) {
    add('Diagnostic', '', finding.id, '', finding.title + ' | ' + finding.trigger +
      ' | Consider: ' + finding.adjustment + ' | Limit: ' + finding.limitation,
    'deterministic tactical geometry rule');
  }
  if (report.diagnostics.length === 0) {
    add('Diagnostic', '', '', '', 'No risks detected by this rule set; other risks are not assessed.',
      'deterministic tactical geometry rule');
  }
  return encodeCsv(rows);
}

export function tacticalReportFilename(fileName: string, plan: SquadPlanKey): string {
  return rosterReportFilename(fileName, 'tactical-' + plan);
}
