import { useTranslation } from 'react-i18next';
import type { compareTransferLineup, evaluateTransferAssumptions } from '@managerhub/domain';
import { formatPounds } from './club-planning-format';

export function TransferScenarioResult({ financial, lineup }: {
  readonly financial: NonNullable<ReturnType<typeof evaluateTransferAssumptions>>;
  readonly lineup: NonNullable<ReturnType<typeof compareTransferLineup>>;
}) {
  const { t } = useTranslation();
  const figures = [
    ['Weekly wage change (£)', financial.wageDelta], ['Projected weekly wage bill (£)', financial.projectedWageBill],
    ['Remaining weekly wage budget (£)', financial.remainingWageBudget], ['Remaining transfer budget (£)', financial.remainingTransferBudget],
    ['Cash after upfront fee (£)', financial.immediateCash], ['Incremental cash vs keep (£)', financial.incrementalCash]
  ] as const;
  const score = (value: number | null) => value === null ? '—' : String(value);
  return <div className="editor-section" role="region" aria-label={t('Transfer scenario result')}>
    <h3>{t('Transfer scenario result')}</h3>
    <p role="status" className="transfer-decisions-status" data-status={financial.status}>{t(financial.status === 'within' ? 'Within modeled limits' : financial.status === 'exceeds' ? 'Modeled limits exceeded' : 'Insufficient financial data')}</p>
    <dl className="editor-profile-grid">
      {figures.map(([label, value]) => <div key={label}><dt>{t(label)}</dt><dd>{formatPounds(value)}</dd></div>)}
      <div><dt>{t('Squad size before / after')}</dt><dd>{lineup.rosterBefore} → {lineup.rosterAfter}</dd></div>
      <div><dt>{t('Role fit before / after')}</dt><dd>{score(lineup.before.complete ? lineup.before.averageRoleScore : null)} → {score(lineup.after.complete ? lineup.after.averageRoleScore : null)}</dd></div>
      <div><dt>{t('Role fit change')}</dt><dd>{score(lineup.fitDelta)}</dd></div>
    </dl>
    <div className="editor-diff-wrap" tabIndex={0} role="region" aria-label={t('Hypothetical starting eleven')}><table className="compare-table" aria-label={t('Hypothetical starting eleven')}>
      <thead><tr><th scope="col">{t('Position')}</th><th scope="col">{t('Before')}</th><th scope="col">{t('After')}</th></tr></thead>
      <tbody>{lineup.before.diagnostics.map(({ slot }) => <tr key={slot.id}>
        <th scope="row">{slot.label}</th>
        <td>{lineup.before.lineup.find(item => item.slot.id === slot.id)?.name ?? '—'}</td>
        <td>{lineup.after.lineup.find(item => item.slot.id === slot.id)?.name ?? '—'}</td>
      </tr>)}</tbody>
    </table></div>
    <p className="module-disclaimer">{t('Unconstrained best-fit XI in the selected formation; not a native lineup. Flat wage delta and one-time fee only; board allocation, registration, bonuses, other revenue and expiry are not modeled.')}</p>
  </div>;
}
