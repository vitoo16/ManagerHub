import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { previewTacticalAlternatives, type RoleInteractionFinding, type SquadSolution, type TacticalDiagnosticId, type TacticalScenario } from '@managerhub/domain';
import { Button } from '@managerhub/ui';

export function TacticalAdvisorPanel({ scenario, solution, busy, canUndo, undoAdjustment, applyAdjustment, applyRoleAdjustment }: {
  readonly scenario: TacticalScenario; readonly solution: SquadSolution | null;
  readonly busy: boolean; readonly canUndo: boolean; readonly undoAdjustment: () => void;
  readonly applyAdjustment: (id: TacticalDiagnosticId) => void;
  readonly applyRoleAdjustment: (finding: RoleInteractionFinding) => void;
}) {
  const { t } = useTranslation();
  const report = useMemo(() => previewTacticalAlternatives(scenario, solution), [scenario, solution]);
  return <section className="tactical-lab__diagnostics" aria-label={t('Tactical advisor')}>
    <h3>{t('Tactical advisor')}</h3>
    <p className="module-disclaimer">{t('Offline rule-based alternatives. Each adjustment is tested separately on the current drawn shape against both rule sets. Fewer cautions do not mean a higher chance of winning.')}</p>
    {!report && <p role="status">{t('Complete XI needed for shape diagnostics')}</p>}
    {report && <p role="status">{t('Current cautions')}: {report.cautions.length}</p>}
    {report?.alternatives.length === 0 && <p>{t('No adjustment suggested by the bounded rules.')}</p>}
    {report && report.alternatives.length > 0 && <ul className="tactical-lab__diagnostic-list">
      {report.alternatives.map(item => <li key={item.warning.key} className="tactical-lab__diagnostic">
        <strong>{t(item.warning.title)}</strong>
        {item.warning.players.length > 0 && <p>{t('Assigned players')}: {item.warning.players.join(', ')}</p>}
        <p>{t(item.explanation)}</p>
        <dl className="editor-profile-grid">
          <div><dt>{t('Cautions before / after')}</dt><dd>{report.cautions.length} → {item.cautionCount}</dd></div>
          <div><dt>{t('Resolved cautions')}</dt><dd>{item.resolved.map(entry => t(entry.title) + (entry.players.length ? ` (${entry.players.join(', ')})` : '')).join(' · ') || '—'}</dd></div>
          <div><dt>{t('New cautions')}</dt><dd>{item.introduced.map(entry => t(entry.title) + (entry.players.length ? ` (${entry.players.join(', ')})` : '')).join(' · ') || '—'}</dd></div>
        </dl>
        <Button variant="quiet" disabled={busy || !item.targetResolved}
          aria-label={item.warning.players.length ? t('Apply suggested adjustment to {{finding}} for {{players}}', { finding: t(item.warning.title), players: item.warning.players.join(', ') }) : t('Apply suggested adjustment to {{finding}}', { finding: t(item.warning.title) })}
          onClick={() => item.adjustment.kind === 'shape'
          ? applyAdjustment(item.adjustment.id) : applyRoleAdjustment(item.adjustment.finding)}>{t('Apply suggested adjustment')}</Button>
      </li>)}
    </ul>}
    {canUndo && <Button variant="quiet" disabled={busy} onClick={undoAdjustment}>{t('Undo last tactical adjustment')}</Button>}
  </section>;
}
