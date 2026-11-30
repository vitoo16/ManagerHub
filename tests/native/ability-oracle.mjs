import { inspectAbilityBudget } from '../../packages/domain/src/ability-budget.ts';

// Compact wire shape of the browser reference; not imported into production.
export function abilitySnapshot(player, build) {
  const { reason: _reason, rcaDiagnostics: report, ...budget } = inspectAbilityBudget(
    'FM2013', build, player.actualCa, player.potentialAbility, 'editor', player
  );
  const valid = value => Number.isInteger(value) && value >= 1 && value <= 200 ? value : null;
  return { ca: valid(player.actualCa), pa: valid(player.potentialAbility), ...budget, rcaDiagnostics: compactRcaReport(report) };
}
export function compactRcaReport(report) {
  const { status, selectedPosition, positionSelectionBasis, observedWeightCoverage } = report;
  return {
      status, selectedPosition, positionSelectionBasis, observedWeightCoverage,
      profile: report.profile ? { profileId: report.profile.profileId, edition: report.profile.edition } : null,
      candidateScores: report.candidateScores.slice(0, 1).map(({ isFallbackMapping }) => ({ isFallbackMapping })),
      foot: report.foot ? { weakerFootRating: report.foot.weakerFootRating, weakerFootWeight: report.foot.weakerFootWeight } : null
  };
}
