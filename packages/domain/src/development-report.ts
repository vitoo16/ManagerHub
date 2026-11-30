import { ATTRIBUTE_LABELS, type PlayerExport } from './player-import';
import type { AbilityVisibility } from './ability-budget';
import { encodeCsv } from './csv';
import { evaluateDevelopmentScenario, type DevelopmentScenario } from './player-development';

const limitations = 'Hypothetical attributes and role-fit heuristic; not predicted training, native RCA, or certified CA feasibility. No save changes.';
const validAbility = (value: number | null | undefined): number | null =>
  typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 200 ? value : null;

export function createDevelopmentReportCsv(
  player: PlayerExport, sourceId: string, edition: string | null, build: string | null,
  scenarios: Readonly<Record<'A' | 'B', DevelopmentScenario>>, visibility: AbilityVisibility
): string {
  const results = {
    A: evaluateDevelopmentScenario(player, edition, build, scenarios.A, visibility),
    B: evaluateDevelopmentScenario(player, edition, build, scenarios.B, visibility)
  };
  return createDevelopmentReportCsvFromResults(player, sourceId, edition, build, scenarios, visibility, results);
}

type ReportResult = Pick<NonNullable<ReturnType<typeof evaluateDevelopmentScenario>>, 'model' | 'rejected' | 'rows' | 'advisoryRcaBefore' | 'advisoryRcaAfter'> & {
  before: {score: number | null; coverage: number};
  after: {score: number | null; coverage: number};
};

/** Formatting only; native consumers supply validated Rust projections. */
export function createDevelopmentReportCsvFromResults(
  player: PlayerExport, sourceId: string, edition: string | null, build: string | null,
  scenarios: Readonly<Record<'A' | 'B', DevelopmentScenario>>, visibility: AbilityVisibility,
  results: Readonly<Record<'A' | 'B', ReportResult | null>>
): string {
  const editor = visibility === 'editor';
  const columns = ['Source', 'Source ID', 'Verification', 'Edition', 'Build', 'Mode', 'Player', 'Scenario', 'Role', 'Position', 'Duty',
    'Reference', 'Model', 'Role fit before', 'Role fit after', 'Coverage (%)', 'Attribute', 'Current', 'Proposed', 'Change', 'Locked', 'Priority'];
  if (editor) columns.push('CA value', 'CA status', 'PA value', 'PA status', 'Advisory RCA before', 'Advisory RCA after');
  columns.push('Limitations');
  const rows: (string | number | null | undefined)[][] = [columns];
  for (const id of ['A', 'B'] as const) {
    const scenario = scenarios[id];
    const result = results[id];
    if (!result || result.rejected.length > 0) throw new Error('Invalid development scenario');
    const context = [player.source, sourceId, player.verification, edition, build, visibility, player.name, id,
      scenario.target.roleId, scenario.target.position, scenario.target.duty, scenario.benchmark,
      result.model, result.before.score, result.after.score, Math.round(result.before.coverage * 100)];
    for (const row of result.rows) {
      const values = [...context, ATTRIBUTE_LABELS[row.key], row.current, row.proposed, row.change, row.locked ? 'Yes' : 'No', row.priority];
      if (editor) values.push(validAbility(player.actualCa), validAbility(player.actualCa) == null ? 'Unavailable' : player.draftCa ? 'Draft' : 'Source',
        validAbility(player.potentialAbility), validAbility(player.potentialAbility) == null ? 'Unavailable' : player.draftPa ? 'Draft' : 'Source',
        result.advisoryRcaBefore, result.advisoryRcaAfter);
      rows.push([...values, limitations]);
    }
  }
  return encodeCsv(rows);
}
